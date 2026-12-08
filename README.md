# Playforge

**Playforge** ist eine auf Arch Linux basierende, für Gaming optimierte Distribution.
Sie wird aus dem offiziellen `archiso`-Releng-Profil gebaut und bringt einen
Live-Desktop (Hyprland, Wayland), einen Installer und ein auf Spiele
abgestimmtes Paket- und Konfigurationsset mit.

> Kein offizielles Arch-Linux-Projekt. Playforge ist ein eigenständiges Profil
> auf Arch-Basis; Support für das Basissystem gibt es im Arch Wiki.

## Enthalten

- **Kernel:** `linux-zen` (Desktop-/Gaming-Kernel) auf dem installierten System,
  `linux` + `linux-zen` auf dem Live-Medium
- **Desktop:** Hyprland (Wayland), SDDM, PipeWire, NetworkManager, BlueZ
- **Sitzungswerkzeuge:** waybar, fuzzel, mako, kitty, hyprpaper, hypridle,
  hyprlock, xdg-desktop-portal-hyprland
- **Gaming:** Steam, Lutris, Wine, Winetricks, GameMode (+ 32-Bit), Gamescope,
  MangoHud (+ 32-Bit), GOverlay, VKD3D
- **Grafik:** Mesa, Vulkan (RADV/ANV/NVK), VA-API, LACT, 32-Bit-Treiber
- **NVIDIA:** optionaler `nvidia-open-dkms` (Turing oder neuer) im Installer
- **Tuning:** Sysctl-Profil, zram, GameMode-Konfiguration, MangoHud-Standardprofil,
  Shader-Cache-Limit, Gamecontroller-udev-Regeln, Leistungsprofile
- **Werkzeuge:** `playforge-install`, `playforge-doctor`, `playforge-tweaks`,
  `playforge-run`, `playforge-update`, `playforge-proton`,
  `playforge-snapshot`, `playforge-rollback`, `playforge-theme`,
  `playforge-hyprland`, `playforge-repo-enable`, `playforge-control-center`,
  `playforge-files`
- **Paketquelle:** signierte pacman-Quelle mit `playforge-tools`,
  `playforge-theme`, `playforge-control-center` und `playforge-files`

## Voraussetzungen für den Build

- Arch Linux (x86_64), aktuell gehalten
- Paket `archiso` (`pacman -S --needed archiso`)
- aktiviertes `[multilib]`-Repository (für Steam und `lib32-*`):
  in `/etc/pacman.conf` `[multilib]` einkommentieren, danach `sudo pacman -Sy`
- `rust` für Control Center und Dateibrowser (`sudo pacman -S --needed rust`);
  im Builder-Container ist Rust enthalten, auf einem Arch-Host ohne Rust wird
  das ISO ohne die beiden Rust-Apps gebaut (Warnung von `build.sh`)
- ca. 25 GB freier Speicher, 8 GB RAM empfohlen
- Internetzugang

Das Profil ist für die aktuelle `archiso`-Version gedacht (Stand 2026). Bei
größeren archiso-Änderungen ggf. das Releng-Profil unter
`/usr/share/archiso/configs/releng` gegenprüfen.

Wer nicht auf einem Arch-Host baut, nutzt den Container bzw. den CI-Workflow
weiter unten; dort ist `archiso` bereits enthalten.

## ISO bauen

```bash
git clone <dieses-repo> playforge && cd playforge
sudo pacman -S --needed archiso
bash build.sh
```

Ergebnis:

```
out/playforge-<datum>-x86_64.iso
out/playforge-<datum>-x86_64.iso.sha256
```

Optionen:

```bash
bash build.sh --keep-work   # Arbeitsverzeichnis für Debugging behalten
bash build.sh --no-check    # Paketprüfung überspringen
```

Der Build dauert je nach CPU und Internet 20–60 Minuten. Das Skript kopiert das
Releng-Profil, legt das Playforge-Overlay darüber, erzeugt Paketliste und
`pacman.conf`, prüft alle Paketnamen gegen die Repos, rebrandet das Bootmenü und
ruft `mkarchiso` auf.

### Automatischer Boot-Smoke-Test

Der Container-/CI-Build prüft das ISO nicht nur auf Boot-Dateien, sondern startet es in QEMU
(q35, TCG) mit OVMF und serieller Konsole. Am Ende von `live-setup` schreibt das
Live-System den Marker `PLAYFORGE_LIVE_READY` auf `/dev/console` und direkt auf
`/dev/ttyS0`. Der Test wartet darauf, erkennt Kernel-Panics und einen frühen
QEMU-Abbruch und bricht nach einem Timeout ab (Standard: 1200 Sekunden). Das
serielle Protokoll liegt unter `out/smoke-test.log`.

Das ISO übergibt dafür `console=tty0 console=ttyS0,115200n8`; die grafische
Konsole bleibt über `tty0` erhalten. Der Marker belegt, dass das Live-Setup
(Overlay, Benutzer, Dienste) abgeschlossen wurde, nicht dass die grafische
Hyprland-Sitzung oder GPU-Treiber funktionieren.

Zusätzlich meldet `live-setup` die erkannte Wayland-Sitzung als
`PLAYFORGE_SESSION=<name>` auf derselben Konsole. Fehlt diese Zeile, bricht
der Test ab: dann wäre die Sitzungswahl im Image wirkungslos, etwa weil der
Helfer nicht ausführbar ist.

Im Container ist QEMU/OVMF bereits installiert. Auf einem Arch-Host direkt:

```bash
sudo pacman -S --needed qemu-system-x86 edk2-ovmf
bash scripts/boot-smoke-test.sh out/playforge-*-x86_64.iso
```

Timeout und Überspringen:

```bash
PLAYFORGE_BOOT_TIMEOUT=1800 bash scripts/boot-smoke-test.sh out/playforge-*-x86_64.iso
PLAYFORGE_SKIP_BOOT_TEST=1 bash scripts/build-iso-container.sh
bash scripts/boot-smoke-test.sh --help
```

### Live-ISO manuell starten

```bash
sudo pacman -S --needed qemu-system-x86 edk2-ovmf
run_archiso -i out/playforge-*-x86_64.iso
```

### Auf USB schreiben

```bash
sudo dd if=out/playforge-*-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

`/dev/sdX` ist der **gesamte** USB-Stick, nicht eine Partition. Alternativ
BalenaEtcher o. Ä. verwenden.

## Reproduzierbarer ISO-Build im Container / CI

Für Windows, macOS und Linux gibt es einen Arch-Builder-Container mit gepinntem
Basis-Image. Standardmäßig nutzt er die tagesaktuellen Mirrors, mit
`ARCHIVE_DATE` einen festen Archive-Snapshot. Er führt `build.sh` aus, prüft
BIOS-/UEFI-Bootabbild, Kernel, Initramfs und SquashFS, startet danach den
QEMU-Boot-Smoke-Test und legt ISO, SHA256, `smoke-test.log` und
`BUILD-INFO.txt` in `out/` ab.

### Lokal (Docker/Podman)

Voraussetzungen: Docker Desktop mit Linux-Containern oder Podman, ca. 25 GB
freier Platz. `mkarchiso` braucht chroot und Mounts, daher läuft der Container
mit `--privileged`; baue damit nur Quellstände, denen du vertraust.

```bash
bash scripts/build-iso-container.sh
```

Auf Windows Git Bash wandelt das Skript die Pfade für Docker Desktop um. Manuell:

```bash
docker build --platform linux/amd64 -t playforge-builder .
mkdir -p out .cache/pacman
docker run --rm --privileged --platform linux/amd64 \
  -e SOURCE_DATE_EPOCH="$(date -u +%s)" \
  -v "$PWD/out:/build/out" \
  -v "$PWD/.cache/pacman:/var/cache/pacman/pkg" \
  playforge-builder
```

Optionen per Umgebung:

| Variable | Standard | Bedeutung |
| --- | --- | --- |
| `ARCHIVE_DATE` | aktuelle Mirrors | Arch-Linux-Archive-Snapshot (`YYYY/MM/DD`); `latest` oder leer = aktuelle Mirrors |
| `SOURCE_DATE_EPOCH` | Commit-Zeit bzw. `1795132800` | Zeitstempel im ISO |
| `PLAYFORGE_BASE_IMAGE` | gepinnter Digest | Basis-Image |
| `PLAYFORGE_PACMAN_CACHE` | `.cache/pacman` | Paketcache auf dem Host |
| `PLAYFORGE_BOOT_TIMEOUT` | `1200` | Timeout des QEMU-Boot-Smoke-Tests in Sekunden |
| `PLAYFORGE_SKIP_BOOT_TEST` | `0` | `1` überspringt den Boot-Smoke-Test |
| `CONTAINER_ENGINE` | automatisch | `docker` oder `podman` |

Beispiel mit festem Paketstand:

```bash
ARCHIVE_DATE=2026/11/20 bash scripts/build-iso-container.sh
```

### Paket- und Docker-Layer-Cache

Der Wrapper legt `.cache/pacman` an und bindet es in den Container als
`/var/cache/pacman/pkg` ein. Pacman verwendet vorhandene Paketarchive weiter und
lädt nur fehlende Versionen. Der Cache enthält reine Paketdateien, keine
aufgelösten Abhängigkeiten; Auflösung und Signaturprüfung erfolgen weiterhin
gegen den gewählten Snapshot bzw. die aktuellen Mirrors. Löschen ist gefahrlos:

```bash
rm -rf .cache/pacman
```

Im CI wird derselbe Pfad über `actions/cache` gesichert. Der Cache-Key enthält
Snapshot und Paketliste; `restore-keys` erlaubt eine teilweise Wiederverwendung
bei geänderter Paketliste, ohne die Versionsauflösung zu verändern.

Das Builder-Image installiert `archiso` in einem eigenen Layer **vor** `COPY`
und vor `SOURCE_DATE_EPOCH`. Dadurch nutzt Docker diesen Layer bei wiederholten
lokalen Builds weiter, solange Basis-Image und `ARCHIVE_DATE` gleich bleiben;
ein neuer Commit-Zeitstempel invalidiert ihn nicht. Im CI sind die
Builder-Layer pro Lauf frisch; dort greift der Paketcache über `actions/cache`.

### GitHub Actions

`.github/workflows/build-iso.yml` baut bei einem Tag `v*` oder manuell über
"Run workflow". Das Artefakt `playforge-iso-<commit>` enthält ISO, `.sha256`,
`BUILD-INFO.txt` und `smoke-test.log` (14 Tage Aufbewahrung). Die Standardwerte
lassen sich als Repository-Variablen überschreiben:

- `PLAYFORGE_ARCHIVE_DATE` (Standard `latest`; fester Snapshot z. B. `2026/11/20`)
- `PLAYFORGE_BASE_IMAGE` (Digest oder Tag)

Der Workflow läuft auf `ubuntu-24.04`, gibt vorher Speicherplatz frei und
startet den Build-Container mit `--privileged`. Der Container prüft die
Boot-Struktur (BIOS- und UEFI-El-Torito), Kernel/Initramfs und das SquashFS und
bootet das ISO anschließend in QEMU (TCG, OVMF, serielle Konsole). Der Test
wartet auf `PLAYFORGE_LIVE_READY`, das `live-setup` nach dem Kopieren des
Overlays und dem Anlegen des Live-Benutzers schreibt. Das Artefakt enthält ISO,
`.sha256`, `BUILD-INFO.txt` und `smoke-test.log`; bei einem Fehler wird das
serielle Protokoll zusätzlich als eigenes Artefakt hochgeladen. Geprüft wird
der Abschluss des Live-Setups, nicht die grafische Sitzung oder GPU/Audio.
Der Boot-Test läuft unter TCG und kann einige Minuten dauern; der Timeout liegt
bei 1200 Sekunden. Optional prüft ein eigener Lauf eine minimale Installation
im Live-System (`install_test` im Workflow bzw.
`scripts/install-smoke-test.sh`).

Weitere Workflows: `publish-iso.yml` veröffentlicht das ISO als Release,
`publish-pacman.yml` baut die signierte Paketquelle, `publish-update.yml` das
Systemupdate, `prune-iso-releases.yml` entfernt alte ISO-Releases.

### Reproduzierbarkeit

Basis-Image-Digest und `SOURCE_DATE_EPOCH` sind festgelegt; mit gesetztem
`ARCHIVE_DATE` auch der Paketstand. Ohne `ARCHIVE_DATE` kommen die Pakete von
den aktuellen Mirrors, dann ist nur der Zeitstempel reproduzierbar.
Bit-identische ISOs sind mit `archiso` derzeit nicht garantiert (u. a.
Dateireihenfolge/Timestamps in SquashFS); `archiso` Issue #247 beschreibt die
Grenzen. Wenn du mit festem `ARCHIVE_DATE` arbeitest, aktualisiere Basis-Image
und Snapshot gemeinsam, sonst kann der ältere Schlüsselring des Images neuere
Pakete nicht verifizieren.

Die Paketcaches ändern die Versionsauflösung nicht: Pacman verwendet nur
Cache-Dateien mit passendem Namen und prüft weiterhin die Signaturen. Sie sind
reine Download-Beschleuniger.

**Hinweis zur Artefaktgröße:** GitHub-Actions-Artefakte sind auf 10 GB pro
Artefakt begrenzt; das ISO ist mehrere GB groß (typisch 2–4 GB). Bei privaten Repositories
zählt es gegen das Actions-Speicherkontingent (Free: 500 MB). Deshalb wird
jedes ISO zusätzlich als Release veröffentlicht (siehe Download).

## Download

Fertige ISOs liegen als GitHub-Release `iso-<commit>` bereit, nicht nur als
CI-Artefakt mit Ablaufdatum. Es wird nur das aktuelle ISO-Release behalten;
ältere werden entfernt, damit der Release-Speicher nicht wächst. GitHub
erlaubt höchstens 2 GiB pro Release-Asset – ein ISO hat rund 3 GB, deshalb
besteht jedes Release aus Teilen:

```bash
iso_tag=$(gh release list -R INDDYtran/playforge-iso-build --limit 20 \
  --json tagName --jq '[.[] | select(.tagName | startswith("iso-"))][0].tagName')
gh release download "$iso_tag" -R INDDYtran/playforge-iso-build
cat playforge-*.iso.part-* > playforge.iso
sha256sum -c playforge-*.iso.sha256
sudo dd if=playforge.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Die Prüfsummendatei ist zusätzlich als `*.sha256.sig` signiert. Der
öffentliche Schlüssel liegt im Repository unter
`overlay/usr/local/share/playforge/signing/update-signing.pub`:

```bash
iso_sha=$(ls playforge-*.iso.sha256)   # nach dem Download
openssl pkeyutl -verify -pubin -inkey update-signing.pub -rawin \
  -in "$iso_sha" -sigfile "$iso_sha.sig"
```

Die Teile lassen sich auch einzeln über die Release-Seite herunterladen;
`REJOIN.txt` im Release nennt Reihenfolge und Prüfsummen, `*.parts.sha256`
prüft die Teile einzeln. `.github/workflows/publish-iso.yml` veröffentlicht
automatisch nur Builds aus `main` und `v*`-Tags; andere Branches und eine
bestimmte Build-ID lassen sich manuell über „Run workflow“ veröffentlichen.
Das Release `system-update` bleibt bewusst das
„latest“-Release, weil `playforge-update` seine Dateien von dort holt.

## Installation

Das Live-System startet direkt in Hyprland (Benutzer `gamer`, ohne Passwort).
Im Terminal oder über das Desktop-Symbol:

```bash
playforge-install
```

Der Installer:

1. zeigt alle Datenträger und verlangt eine doppelte Bestätigung (der Ziel-Datenträger wird **komplett gelöscht**),
2. richtet UEFI (GPT + ESP) oder BIOS (GPT + BIOS-Boot-Partition) ein,
3. formatiert ext4 oder btrfs (Subvolumes `@` und `@home`, zstd-Komprimierung),
4. installiert das Paketset aus `packages.target` (Internet erforderlich),
5. legt Benutzer, Locale, Tastatur, Hostname, zram und Dienste an,
6. installiert systemd-boot (UEFI) bzw. GRUB (BIOS) und einen
   `linux-lts`-Fallback-Eintrag,
7. installiert bei Bedarf den NVIDIA-Treiber,
8. richtet die signierte Playforge-Paketquelle ein und installiert daraus
   `playforge-tools`, `playforge-theme`, `playforge-control-center` und
   `playforge-files`.

**Voraussetzungen:** 32 GB Datenträger (mehr für Spiele), Internetzugang,
UEFI- oder BIOS-System. Eine vorhandene Windows-Installation auf derselben
Platte wird nicht erhalten – der Installer partitioniert die ganze Platte neu.

### NVIDIA

Für NVIDIA führt der Installer `nvidia-open-dkms` als Option für Turing
(RTX 20xx) oder neuer; die Grafikkartengeneration prüft er nicht. Ältere
Karten laufen mit Mesa/NVK (Live-Medium und Basissystem nutzen
`nouveau`/NVK). Bei aktivem Secure Boot müssen die per DKMS
gebauten Module signiert werden, sonst laden sie nicht; im Zweifel Secure Boot
im UEFI deaktivieren. Der DKMS-Build dauert bei der Installation einige Minuten.

## Nach der Installation

```bash
playforge-doctor                      # Systemcheck: Treiber, Vulkan, 32-Bit, Tuning
playforge-doctor --bundle             # zusätzlich Support-Archiv schreiben
playforge-tweaks status               # aktuelles Leistungsprofil
sudo playforge-tweaks performance     # dauerhaft maximale CPU-Leistung
sudo playforge-tweaks balanced        # ausgewogen (Standard)
sudo playforge-tweaks reset           # Profil entfernen
```

Das Profil wird in `/etc/playforge/profile` gespeichert und beim Booten von
`playforge-profile.service` angewendet. Für Supportfälle sammelt
`playforge-doctor --bundle` Journal, dmesg, PCI-, USB-, Vulkan- und
Paketinfos in einem Archiv und entschärft Benutzer-, Host- und Gerätenamen.
Der Pfad steht am Ende; vor dem Teilen hineinsehen.

### Paketquelle (pacman)

Die Playforge-eigenen Bestandteile kommen aus einer eigenen, signierten
pacman-Quelle statt nur aus dem Overlay:

| Paket | Inhalt |
| --- | --- |
| `playforge-tools` | Skripte, systemd-Units, Konfiguration, Snapshot-Hook, Repository-Schlüssel |
| `playforge-theme` | Theme, Wallpaper, Plymouth- und SDDM-Grafik |
| `playforge-control-center` | Control Center als Binary, Eintrag und Icon |
| `playforge-files` | Dateibrowser als Binary, Eintrag und Icon |

Der Installer richtet die Quelle automatisch ein. Auf bestehenden Systemen
einmalig:

```bash
sudo playforge-repo-enable   # Schlüssel importieren, Quelle eintragen, Pakete installieren
sudo pacman -Syu
```

Die Quelle steht unter
`https://inddytran.github.io/playforge-iso-build/x86_64`, die Konfiguration in
`/etc/pacman.d/playforge.conf`, der öffentliche Schlüssel unter
`/usr/share/playforge/pacman-repo.asc`. Danach laufen Updates über
`sudo pacman -Syu` (oder Control Center → Arch-Basis); ältere Versionen lassen
sich aus dem Paketcache installieren. Details:
`packaging/pacman/README.md`.

### Systemupdate ohne neues ISO

Auf Systemen mit installierter Paketquelle gehören die Playforge-Dateien
pacman; `playforge-update` erkennt das und verweist auf `pacman -Syu`. Der
folgende Tar-Weg bleibt für ältere Installationen ohne Paketquelle und als
Notfall (`PLAYFORGE_UPDATE_LEGACY=1`).

`playforge-update` holt die Playforge-Systemdateien – Skripte, Theme,
Konfiguration, Control Center und Dateibrowser – aus einem GitHub-Release und
ersetzt nur diese Dateien. Kernel, Pakete, Bootloader und Benutzerdaten bleiben
unangetastet; es wird also kein neues ISO gebraucht.

```bash
playforge-update --check      # gibt es etwas Neues? (Exit 10 = ja)
sudo playforge-update         # anwenden
sudo playforge-update --dry-run   # zeigen, was getauscht würde
sudo playforge-update --rollback  # letzte Sicherung zurückholen (nur ohne Paketquelle)
```

Ablauf: Das Skript liest `playforge-update.version` aus dem Release
`system-update` (`releases/latest` von `INDDYtran/playforge-iso-build`),
vergleicht sie mit `/etc/playforge/version`, lädt `playforge-update.tar.gz`
samt Prüfsumme und Signatur, prüft **jede** Datei gegen das mitgelieferte
Manifest und schreibt erst dann. Vorher sichert es die betroffenen Dateien samt Rechten
unter `/var/lib/playforge/backups` (die letzten drei Stände). Dateien, die aus
dem Projekt verschwunden sind, werden entfernt.

Geschrieben wird nur innerhalb fester Bereiche (`/usr/local/bin`,
`/usr/local/lib/playforge`, `/usr/local/share/playforge`, die
Playforge-Dateien unter `/usr/share`, `/etc/…`). Alles andere lehnt der
Updater ab. Quelle und Ziel lassen sich für Tests umlenken:

```bash
PLAYFORGE_UPDATE_REPO=owner/repo
PLAYFORGE_UPDATE_BASE=file:///tmp/release
PLAYFORGE_UPDATE_ROOT=/tmp/testwurzel
```

Damit man nicht selbst nachsehen muss, prüft `playforge-update-check.timer` das
Update einmal täglich (plus 10 Minuten nach dem Booten) und schreibt das
Ergebnis still nach `/var/lib/playforge/update-status`. Der Tab „Updates“ im
Control Center zeigt darauf „Update verfügbar“ bzw. „aktuell“, die installierte
Version und den Zustand des Prüf-Timers. Installiert
wird dabei nichts: Wer das Update will, führt `sudo pacman -Syu` aus (ohne
Paketquelle `sudo playforge-update`). Der Installer schaltet den Timer ein;
auf dem Tar-Weg holt `playforge-update` ihn nach, falls er auf einem älteren
System noch fehlt.

Veröffentlicht wird das Update von `.github/workflows/publish-update.yml`:
bei Änderungen an `overlay/`, `control-center/`, `file-browser/` oder den
Build-Skripten und manuell über "Run workflow". Der Lauf baut Control Center
und Dateibrowser im Builder-Container, packt Overlay und beide Binaries zu
`playforge-update.tar.gz` (mit `manifest.tsv`) und lädt Archiv, Prüfsumme und
Version in das Release `system-update`. Paketupdates (pacman, Flatpak) macht
dieses Werkzeug bewusst nicht.

### Signaturen

`playforge-update.version` und `playforge-update.tar.gz` werden mit einem
Ed25519-Schlüssel signiert (`*.sig`). Der öffentliche Schlüssel liegt im Image
unter `/usr/local/share/playforge/signing/update-signing.pub`; der Updater
prüft beide Signaturen, bevor er die Prüfsumme auswertet oder etwas schreibt.
Fehlt eine Signatur oder passt sie nicht, bricht er ab – auch bei `--check`.
Die Prüfsumme allein käme aus derselben Quelle wie das Archiv und würde einen
übernommenen Repository-Zugang nicht erkennen.

Schlüsselrotation: neues Paar mit `scripts/generate-signing-key.sh` erzeugen,
den öffentlichen Schlüssel ins Image legen und ein Update **mit dem alten
Schlüssel** veröffentlichen (Secret noch nicht tauschen). Erst nach diesem
Release das Repository-Secret `PLAYFORGE_SIGNING_KEY` auf den neuen privaten
Schlüssel setzen. Der private Schlüssel gehört nie ins Repository.

### Snapshots und Rollback (btrfs)

Auf btrfs legt ein pacman-Hook vor jeder Pakettransaktion einen
schreibgeschützten Snapshot des Wurzelsystems an (`playforge-snapshot`,
Aufbewahrung: 10). Die Snapshots liegen im Top-Level-Subvolume unter
`@snapshots`, also außerhalb von `@` und `@home`.

```bash
sudo playforge-snapshot --list
sudo playforge-snapshot          # zusätzlicher Snapshot von Hand
```

Zurückholen geht nur von einem Live-Medium, weil das laufende
Wurzel-Subvolume nicht ersetzt werden kann:

```bash
sudo mount -o subvolid=5 /dev/nvme0n1p2 /mnt
sudo playforge-rollback --root /mnt --list
sudo playforge-rollback --root /mnt --restore 20261122T120000Z-auto
```

Das bisherige `@` bleibt als `@pre-rollback-<zeit>` erhalten, `@home` wird
nicht angefasst. Auf ext4 sind keine Snapshots verfügbar; der Hook läuft dort
ins Leere.

### Playforge-Theme

Live-System und installiertes System verwenden das Design **Yozakura**
(Nachtkirschblüte): Anime-Nacht über Schichtbergen, Nachtindigo als
Grundfläche, Kirschblüte als Akzent, Mondlicht für Auszeichnungen, weiche
Rundungen statt harter Kanten. Dazu gehören das Playforge-Wallpaper
(Mond, Torii, Kirschzweig, treibende Blütenblätter), ein eigener
Splashscreen, der SDDM-Anmeldebildschirm, das Plymouth-Theme und ein
Icon-Theme auf Breeze-Basis.

| Rolle | Farbe |
| --- | --- |
| Grundfläche | `#120F24` (Nachtindigo) |
| Karten und Flächen | `#221B3C` / `#2E264C` |
| Text | `#FFF6EE` (Mondlicht) |
| Akzent | `#F2A6B8` (Kirschblüte) |
| Auszeichnung | `#F6D696` (Gold) |
| Status | `#96D8B2` OK, `#F0C882` Warnung, `#EC828C` Fehler |

Hyprland, waybar, fuzzel, mako, hyprlock und kitty nutzen dieselben Werte
(siehe `/etc/hypr`, `/etc/waybar`, `/etc/fuzzel`, `/etc/mako`). Die Schriften Geist
und Geist Mono liegen systemweit unter `/usr/share/fonts/Geist/` und werden
von `playforge-theme` mit ausgeliefert; dieselben Dateien bündeln auch Control
Center und Dateibrowser ein.

Die Bildmarken (Wallpaper, Boot-Splash, Splash-Vorschau, Logo) erzeugt
`scripts/generate-branding.py` deterministisch; die SVG-Icons liegen direkt
im Overlay. Die Einrichtung übernimmt
`/usr/local/lib/playforge/apply-theme.sh` (SDDM-Theme, Geist-Schriften); das
Wallpaper kommt von hyprpaper aus `/etc/hypr/hyprpaper.conf`.

Theme in der laufenden Sitzung erneut anwenden:

```bash
playforge-theme
```

Ein KDE-Plasma-Theme liegt weiterhin bei, falls Plasma später nachinstalliert
wird: `org.playforge.desktop` erscheint dann unter
*Systemeinstellungen → Erscheinungsbild → Globales Design*.

### Boot-Splash

Gebootet wird über syslinux (BIOS) und GRUB (UEFI); GRUB lädt den Kernel
selbst und umgeht damit Firmware, die den Arch-Kernel nicht direkt starten
kann (u. a. VirtualBox mit aktiviertem EFI).

Der Start ist von der Initramfs bis zum Login durchgehend gebrandet:
Plymouth zeigt die Anime-Nacht mit Emblem und Blütenlicht-Rahmen
(`/usr/share/plymouth/themes/playforge`); das
BIOS-Bootmenü und der SDDM-Anmeldebildschirm setzen das Design fort. `build.sh`
trägt den `plymouth`-Hook in die archiso-Konfiguration ein, nimmt das Theme
über `FILES=` mit in die Initramfs und prüft anschließend, dass es dort
ankommt. Der Installer (`configure-target.sh`) richtet Hook und Kernelzeile
(`splash quiet loglevel=3`) auch im Zielsystem ein; auf paketverwalteten
Systemen kommt das Theme aus der Paketquelle, der Tar-Updater liefert
Änderungen an ältere Installationen nach.

Splash dauerhaft abschalten: `splash` aus der Kernelzeile entfernen
(systemd-boot: `/boot/loader/entries/*.conf`, GRUB: `GRUB_CMDLINE_LINUX_DEFAULT`).

### Grafik und Sitzung (Wayland)

Playforge startet in **Hyprland**; weitere Wayland-Sitzungen bietet SDDM an,
sobald sie installiert sind. X11-Programme laufen über `xorg-xwayland` (Steam,
Proton, ältere Spiele), Firefox wird per `MOZ_ENABLE_WAYLAND=1` in
`/etc/environment.d/90-playforge.conf` auf Wayland festgelegt.

Die bevorzugte Sitzung steht in `/etc/playforge/session` (`hyprland`). Der
Helfer `/usr/local/lib/playforge/wayland-session` liest diese Vorgabe, nimmt
`hyprland.desktop` und weicht sonst auf die erste installierte Sitzung aus –
eine selbst nachinstallierte Sitzung bleibt also immer anmeldbar. `live-setup`
und `configure-target.sh` tragen das Ergebnis als Autologin- bzw.
Standard-Sitzung ein; SDDM kennt kein `DefaultSession`, die Vorauswahl steht
in `/var/lib/sddm/state.conf`.

Umschalten und einrichten:

```bash
playforge-hyprland                      # Status: Sitzung, Pakete, Vorgaben
sudo playforge-hyprland --install       # Hyprland und Helfer nachinstallieren
sudo playforge-hyprland --on            # Hyprland als Anmeldung (Standard)
sudo playforge-hyprland --off           # Vorgabe löschen, SDDM wählt selbst
playforge-hyprland --setup-user         # Systemvorgaben nach ~/.config kopieren
```

Die Konfiguration liegt systemweit unter `/etc/hypr` (hyprland.conf,
hyprpaper.conf, hypridle.conf), `/etc/waybar`, `/etc/mako` und `/etc/fuzzel`;
eigene Dateien im Nutzer haben immer Vorrang. `kitty` kommt aus
`/etc/skel/.config/kitty/kitty.conf`.

Bei NVIDIA setzt der Installer `nvidia_drm.modeset=1` in die Kernelzeile,
ohne das weder KWin noch Hyprland eine Wayland-Sitzung aufbaut. Der
Anmeldebildschirm bleibt der X11-Greeter; der Wayland-Greeter gilt in SDDM
0.21 als experimentell.

### Playforge Control Center

`playforge-control-center` bündelt Systemstatus und Einstellungen in einer
Rust-Applikation (egui). Ein einzelnes Binary ohne Webserver und ohne
GTK/Qt-Bibliotheken; es nutzt die systemüblichen X11-/Wayland-Bibliotheken.
Start über das Anwendungsmenü oder `playforge-control-center`.

- **Übersicht** – Kernel, CPU, RAM/zram, GPU, Vulkan, Paketstand und eine
  Checkliste, was für Steam und Proton eingerichtet ist
- **Arch-Basis** – laufender Kernel, Keyring, pacman-Version, Spiegelliste,
  `pacman -Syu` mit Live-Ausgabe, Kernel-Status und Wartung
- **Updates** – pacman-, AUR- und Flatpak-Prüfung, GitHub-Systemupdate mit
  Rollback, ISO-Download sowie ein systemd-Timer für tägliche oder wöchentliche
  Automatik
- **Gaming** – GameMode-Parameter in `/etc/gamemode.ini`, MangoHud-Profile und
  ein Konfigurator für `playforge-run`-Startoptionen
- **Leistung** – Profil `performance`/`balanced`/`reset` über
  `playforge-tweaks`, Live-Werte (Governor, EPP, `vm.max_map_count`, BBR) und
  das Shader-Cache-Limit
- **Grafik** – GPUs mit Kernel-Treiber, Vulkan-ICDs, 32-Bit-Unterstützung,
  `vulkaninfo --summary` und `nvidia-smi`
- **Feintuning** – CPU-Governor und Energy-Performance-Preference (dauerhaft
  über `playforge-cpu-tune.service`), `vm.swappiness`,
  `vm.vfs_cache_pressure`, `vm.max_map_count` und Inotify-Limits,
  Datenträger-Scheduler per udev-Regel sowie `MESA_GLTHREAD`,
  `AMD_VULKAN_ICD` und `RADV_PERFTEST`
- **Presets** – fertige Bündel für Competitive, Balanced, Kino, Leise und
  Handheld (Profil, CPU, Shader-Cache, GameMode, MangoHud, Kernel-Parameter)
- **Dienste** – Start/Stopp und Autostart der Playforge-relevanten
  systemd-Units
- **Diagnose** – `playforge-doctor` aufbereitet nach OK, Warnung und Fehler
- **Protokolle** – `journalctl -b`, gefiltert nach Playforge-Diensten

Systemänderungen schreibt die App niemals selbst: Sie ruft
`/usr/local/lib/playforge/control-helper.sh` über `pkexec` auf (auf dem
Live-Medium über das passwortlose sudo von `gamer`). Der Helfer prüft Befehle
und Werte gegen feste Listen; freie Pfade oder Unit-Namen nimmt er nicht an.
Das Feintuning landet in `/etc/playforge/cpu.conf`,
`/etc/sysctl.d/99-playforge-zz-tuning.conf`,
`/etc/udev/rules.d/60-playforge-io-scheduler.rules` und
`/etc/environment.d/90-playforge.conf`. Das Control Center schreibt
`/etc/playforge/updates.conf` sowie
`/etc/systemd/system/playforge-autoupdate.{service,timer}` und merkt sich den
letzten Lauf in `/var/lib/playforge/last-update`.

Selbst bauen und testen:

```bash
bash scripts/build-control-center.sh   # out/control-center/playforge-control-center
./out/control-center/playforge-control-center
```

`build.sh` baut die App automatisch, sofern `cargo` vorhanden ist, und legt sie
in das Live-System und in die Installation.

### Playforge Files

`playforge-files` ist der Dateibrowser der Distribution – ebenfalls eine
Rust-Applikation (egui), ein einzelnes Binary ohne Webserver oder
GTK/Qt-Abhängigkeiten. Start über das Anwendungsmenü, den Starter
„Playforge Dateien“ oder `playforge-files`.

- **Navigation** – Seitenbereich mit persönlichem Ordner, XDG-Ordnern
  (auch lokalisiert), Dateisystem und eingehängten Datenträgern; Zurück,
  Vorwärts, übergeordneter Ordner und klickbare Pfadleiste
- **Liste** – Ordner zuerst, sortierbar nach Name, Größe oder Änderungsdatum,
  versteckte Dateien per Strg+H, Filterfeld für den aktuellen Ordner
- **Vorschau** – Text- und Quelltextdateien (bis 96 KB), Bilder bis 64 MB,
  Metadaten mit Größe, Datum und Unix-Rechten
- **Aktionen** – Öffnen über `xdg-open`, Umbenennen (F2), neuer Ordner,
  Löschen (Entf) und Pfad kopieren; gelöscht wird über `gio trash` bzw.
  `trash-put`, nur ohne diese Werkzeuge endgültig
- **Tastatur** – Pfeiltasten wählen, Enter öffnet, Rücktaste geht nach oben,
  F5 liest neu ein, Strg+F setzt den Fokus ins Filterfeld, Esc leert den Filter

Selbst bauen und testen:

```bash
bash scripts/build-file-browser.sh   # out/file-browser/playforge-files
./out/file-browser/playforge-files
```

`build.sh` baut auch diese App automatisch, sofern `cargo` vorhanden ist, und
legt sie in das Live-System und in die Installation. Auf paketverwalteten
Systemen kommt sie mit `pacman -Syu`; der Tar-Updater liefert sie an ältere
Installationen nach.

### Spiele mit GameMode/MangoHud/Gamescope starten

In Steam als Startoption:

```
playforge-run --hud -- %command%
```

Weitere Varianten:

```bash
playforge-run --hud -- ./spiel            # GameMode + MangoHud
playforge-run --no-gamemode --hud -- ...  # nur MangoHud
playforge-run --gamescope --resolution 2560x1440 -- %command%
```

### GE-Proton und Flathub

GE-Proton lässt sich ohne AUR installieren:

```bash
playforge-proton                          # neueste Version nach Steam
playforge-proton --list
playforge-proton --remove GE-Proton10-1
```

Das Skript lädt nur von den offiziellen GE-Proton-Releases und prüft die
SHA512-Prüfsumme. Danach Steam neu starten und das Proton in den
Spieleigenschaften auswählen. Flathub ist im installierten System als
System-Remote eingerichtet, damit auch Heroic, Bottles oder ProtonUp-Qt ohne
AUR funktionieren:

```bash
flatpak install flathub com.heroicgameslauncher.hgl
```

### Was das Tuning macht

| Datei | Wirkung |
| --- | --- |
| `/etc/sysctl.d/90-playforge.conf` | `vm.max_map_count` für Proton-Spiele, niedriges `swappiness`, Inotify-Limits, BBR |
| `/etc/systemd/zram-generator.conf` | zram-Swap (zstd, max. 16 GB) statt Platten-Swap |
| `/etc/gamemode.ini` | GameMode setzt während des Spiels den Performance-Governor |
| `/etc/security/limits.d/20-playforge.conf` | hohe Datei-Limits (Steam/Proton) |
| `/etc/environment.d/90-playforge.conf` | großer Mesa-Shader-Cache, NVIDIA-Cache ohne Auto-Löschung |
| `/etc/udev/rules.d/60-playforge-gamepads.rules` | kein USB-Ruhezustand für gängige Controller |
| `/etc/skel/.config/MangoHud/MangoHud.conf` | Standard-HUD (FPS, Frametime, Temperaturen) |
| `/etc/skel/.config/gamemode.ini` | benutzerspezifische GameMode-Config |
| `/etc/sysctl.d/99-playforge-zz-tuning.conf` | vom Control Center gesetzte Kernelwerte (überschreiben das Standard-Tuning) |
| `/etc/playforge/cpu.conf` + `playforge-cpu-tune.service` | Governor/EPP beim Booten wiederherstellen |
| `/etc/udev/rules.d/60-playforge-io-scheduler.rules` | Datenträger-Scheduler für SSD/NVMe |
| `/etc/playforge/updates.conf` + `playforge-autoupdate.timer` | automatische System- und Flatpak-Updates |

## Projektstruktur

```
build.sh                     Build-Skript (Arch-Host)
Dockerfile                   Gepinnter Arch-Builder-Container
.dockerignore                Build-Kontext des Containers
.github/workflows/           ISO-Build, Release, Paketquelle, Systemupdate, Aufräumen
scripts/
  build-iso-container.sh     Lokaler Docker-/Podman-Build
  build-control-center.sh    Control Center (Rust) lokal bauen
  build-file-browser.sh      Dateibrowser (Rust) lokal bauen
  pack-update.sh             Systemupdate-Archiv für das GitHub-Release bauen
  publish-iso-parts.sh       ISO in Release-Teile unter 2 GiB zerlegen
  sign-release-assets.sh     Release-Dateien mit Ed25519 signieren
  generate-signing-key.sh    neues Signaturschlüsselpaar erzeugen
  container-entrypoint.sh    Build, Verify, Boot-Test und BUILD-INFO im Container
  verify-iso.sh              BIOS-/UEFI-/Kernel-/SquashFS-Prüfung
  verify-latest-release.sh   prüft, dass system-update „latest“ bleibt
  boot-smoke-test.sh         QEMU/OVMF-Boottest mit serieller Konsole
  install-smoke-test.sh      minimale Installation im Live-System testen
packaging/pacman/            Signierte pacman-Quelle (PKGBUILDs, Build, Prüfung)
  build-repo.sh              Pakete bauen, Datenbank signieren
  check-coverage.sh          jede Overlay-Datei genau einem Paket zuordnen
  playforge-*/PKGBUILD       Pakete für Tools, Theme, Control Center, Files
design/                      Schriften und HTML-Vorschauen (Control-Center-Mockup)
control-center/              Control Center für Linux (Rust, egui)
  src/                       Fenster, Seiten, Systemabfragen, Aktionen
  Cargo.toml                 Abhängigkeiten und Release-Profil
file-browser/                Dateibrowser für Linux (Rust, egui)
  src/                       Fenster, Dateiliste, Vorschau, Dateisystem
  Cargo.toml                 Abhängigkeiten und Release-Profil
profile/                     Overlay auf das archiso-Releng-Profil
  profiledef.sh              ISO-Name, Label, Bootmodi, Rechte
  airootfs/                  Nur Live-System (SDDM-Autologin, Live-Setup)
overlay/                     Dateien für Live-System *und* Installation
  etc/                       pacman.conf (multilib), Sysctl, zram, GameMode, udev, skel
  etc/hypr/                  Hyprland, hyprpaper und hypridle (Yozakura)
  etc/waybar/                Panel-Konfiguration und CSS
  etc/mako/                  Benachrichtigungen
  etc/fuzzel/                Anwender
  etc/xdg/                   KDE-Standardwerte (nur für nachinstalliertes Plasma)
  usr/local/bin/             playforge-install/-doctor/-tweaks/-run/-theme,
                             playforge-proton, playforge-snapshot/-rollback,
                             playforge-hyprland, playforge-update,
                             playforge-repo-enable
  usr/local/lib/playforge/   configure-target.sh, control-helper.sh,
                             wayland-session, Theme-Skripte
  usr/local/share/playforge/ Paketliste, Signaturschlüssel und Branding
  usr/share/                 Theme, Wallpaper, Farbschema, Icons, Logo,
                             Menüeinträge, Plymouth-Theme und Snapshot-Hook
scripts/generate-branding.py Bildmarken (Wallpaper, Splash, Logo) erzeugen
```

Der Paketcache unter `.cache/pacman/` wird beim Container-Build angelegt und ist
nicht versioniert.

## Bekannte Grenzen

- Nur x86_64.
- Installation benötigt Internet (kein Offline-Installer).
- Keine LUKS-Verschlüsselung und kein Dual-Boot-Resize im Installer (gesamte Platte).
- Kein Secure-Boot-Signing.
- Snapshots gibt es nur auf btrfs und sie werden vor pacman-Transaktionen
  angelegt; zurückholen geht über ein Live-Medium (`playforge-rollback`), nicht
  aus dem laufenden System. Der Installer liefert Hook und `playforge-snapshot`
  mit, aber keine grafische Oberfläche für Snapshots.
- Die eigene Paketquelle enthält nur die vier Playforge-Bestandteile, kein
  vollständiges Distributions-Repository; AUR ist nicht vorkonfiguriert.
  GE-Proton (`playforge-proton`) und Flathub sind vorbereitet; für andere
  AUR-Pakete wie `vkbasalt` muss der AUR weiterhin manuell eingerichtet werden
  (`sudo pacman -S --needed base-devel git`).
- Der Live-Desktop läuft bei NVIDIA ohne proprietären Treiber (nouveau/NVK).
- Hyprland ist die einzige mitgelieferte Sitzung, aber nicht gegen
  Anticheat-Spiele getestet; die Spiele laufen trotzdem, weil ihre eigenen
  Launcher (Steam, Lutris) unter Hyprland über XWayland starten. Eine andere
  Sitzung lässt sich nachinstallieren, SDDM bietet sie dann automatisch an.
- Die Hyprland-Konfiguration liegt systemweit unter `/etc/hypr`; eigene
  Dateien im Nutzer verdecken sie, ohne dass Playforge sie überschreibt.
- Der automatische Boot-Test prüft den Abschluss des Live-Setups und die
  erkannte Wayland-Sitzung über serielle Marker; Grafik, GPU-Treiber und Audio
  werden in QEMU nicht getestet. Der Installationstest läuft nur auf
  Anforderung und prüft eine minimale Installation.
- Arch ist ein Rolling Release: Updates können manuelle Eingriffe erfordern.
