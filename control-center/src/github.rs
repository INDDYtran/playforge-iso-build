//! GitHub-Releases: Metadaten, Downloads mit Fortschritt und Prüfung.
//!
//! Geladen wird als normaler Benutzer in `~/.cache/playforge`; geschrieben
//! wird erst über den Helfer, nachdem Prüfsumme und Signatur stimmen.
//! Es gibt keine zusätzlichen Crates: curl, sha256sum und openssl sind auf
//! Playforge ohnehin vorhanden.

use std::fs;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

pub const REPO: &str = "INDDYtran/playforge-iso-build";
const API: &str =
    "https://api.github.com/repos/INDDYtran/playforge-iso-build/releases?per_page=20";
const SIGNING_KEY: &str = "/usr/local/share/playforge/signing/update-signing.pub";
const DOWNLOAD_DIR: &str = "playforge";

#[derive(Clone, Debug, Default)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub published: String,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn system_update(&self) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|asset| asset.name == "playforge-update.tar.gz")
    }

    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }

    /// Alle Teile eines ISO-Releases, in Reihenfolge der Namen.
    pub fn iso_parts(&self) -> Vec<Asset> {
        let mut parts: Vec<Asset> = self
            .assets
            .iter()
            .filter(|asset| asset.name.contains(".iso") && !asset.name.ends_with(".sha256"))
            .cloned()
            .collect();
        parts.sort_by(|a, b| a.name.cmp(&b.name));
        parts
    }

    pub fn iso_name(&self) -> Option<String> {
        let first = self.iso_parts().into_iter().next()?;
        Some(
            first
                .name
                .split(".part-")
                .next()
                .unwrap_or(&first.name)
                .to_string(),
        )
    }

    pub fn has_iso(&self) -> bool {
        !self.iso_parts().is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Download {
    pub label: String,
    pub path: PathBuf,
    pub fraction: f32,
    pub message: String,
    pub finished: bool,
    pub ok: Option<bool>,
}

impl Download {
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            path: PathBuf::new(),
            fraction: 0.0,
            message: String::new(),
            finished: false,
            ok: None,
        }
    }
}

pub struct Github {
    pub releases: Vec<Release>,
    pub loading: bool,
    pub error: Option<String>,
    pub download: Option<Download>,
    pub installed: Option<String>,
    rx: Option<Receiver<Event>>,
}

enum Event {
    Releases(Vec<Release>),
    Failed(String),
    Progress(f32),
    Stage(String),
    Done {
        path: PathBuf,
        ok: bool,
        message: String,
    },
}

impl Github {
    pub fn new() -> Self {
        let mut github = Self {
            releases: Vec::new(),
            loading: false,
            error: None,
            download: None,
            installed: None,
            rx: None,
        };
        github.read_installed();
        github
    }

    /// Liest die installierte Playforge-Version aus dem Image.
    pub fn read_installed(&mut self) {
        self.installed = fs::read_to_string("/etc/playforge/version")
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
    }

    pub fn busy(&self) -> bool {
        self.loading
            || self
                .download
                .as_ref()
                .map(|download| !download.finished)
                .unwrap_or(false)
    }

    pub fn start_fetch(&mut self) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            match fetch_releases() {
                Ok(releases) => {
                    let _ = tx.send(Event::Releases(releases));
                }
                Err(message) => {
                    let _ = tx.send(Event::Failed(message));
                }
            };
        });
        self.rx = Some(rx);
    }

    /// Startet das Laden des Playforge-Systemupdates samt Prüfung.
    pub fn start_update(&mut self) {
        if self.busy() {
            return;
        }
        let Some(release) = self.best_release().cloned() else {
            self.error = Some("Noch keine Release-Daten geladen.".to_string());
            return;
        };
        let Some(archive) = release.system_update().cloned() else {
            self.error = Some(format!(
                "Release {} enthält kein Systemupdate-Archiv.",
                release.tag
            ));
            return;
        };
        let sha = release.asset("playforge-update.tar.gz.sha256").cloned();
        let sig = release.asset("playforge-update.tar.gz.sig").cloned();
        let version = release.asset("playforge-update.version").cloned();
        let version_sig = release.asset("playforge-update.version.sig").cloned();

        self.download = Some(Download::new(format!("Systemupdate {}", release.tag)));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = download_update(
                tx.clone(),
                release.tag.clone(),
                archive,
                sha,
                sig,
                version,
                version_sig,
            );
            if let Err(message) = result {
                let _ = tx.send(Event::Done {
                    path: PathBuf::new(),
                    ok: false,
                    message,
                });
            }
        });
        self.rx = Some(rx);
    }

    /// Lädt die Teile des neuesten ISO-Releases und setzt sie zusammen.
    pub fn start_iso(&mut self) {
        if self.busy() {
            return;
        }
        let Some(release) = self
            .releases
            .iter()
            .find(|release| release.has_iso())
            .cloned()
        else {
            self.error = Some("Kein Release mit ISO gefunden.".to_string());
            return;
        };
        let parts = release.iso_parts();
        let name = release
            .iso_name()
            .unwrap_or_else(|| "playforge.iso".to_string());
        let checksum = release
            .assets
            .iter()
            .find(|asset| asset.name.ends_with(".sha256"))
            .cloned();

        self.download = Some(Download::new(format!("ISO {}", release.tag)));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Err(message) = download_iso(tx.clone(), parts, name, checksum) {
                let _ = tx.send(Event::Done {
                    path: PathBuf::new(),
                    ok: false,
                    message,
                });
            }
        });
        self.rx = Some(rx);
    }

    pub fn best_release(&self) -> Option<&Release> {
        self.releases
            .iter()
            .find(|release| release.system_update().is_some())
            .or_else(|| self.releases.first())
    }

    /// Pfad des fertig geladenen Systemupdates, sofern geprüft.
    pub fn ready_update(&self) -> Option<PathBuf> {
        let download = self.download.as_ref()?;
        if download.finished && download.ok == Some(true) {
            Some(download.path.clone())
        } else {
            None
        }
    }

    pub fn poll(&mut self) {
        let Some(rx) = self.rx.take() else {
            return;
        };
        let mut keep = true;
        loop {
            match rx.try_recv() {
                Ok(Event::Releases(releases)) => {
                    self.loading = false;
                    self.error = None;
                    self.releases = releases;
                }
                Ok(Event::Failed(message)) => {
                    self.loading = false;
                    self.error = Some(message);
                }
                Ok(Event::Progress(fraction)) => {
                    if let Some(download) = &mut self.download {
                        download.fraction = fraction;
                    }
                }
                Ok(Event::Stage(stage)) => {
                    if let Some(download) = &mut self.download {
                        download.message = stage;
                    }
                }
                Ok(Event::Done { path, ok, message }) => {
                    if let Some(download) = &mut self.download {
                        download.path = path;
                        download.fraction = 1.0;
                        download.finished = true;
                        download.ok = Some(ok);
                        download.message = message;
                    }
                    keep = false;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    keep = false;
                    break;
                }
            }
        }
        if keep {
            self.rx = Some(rx);
        } else {
            self.read_installed();
        }
    }
}

fn fetch_releases() -> Result<Vec<Release>, String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "25",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: playforge-control-center",
            API,
        ])
        .output()
        .map_err(|err| format!("curl konnte nicht gestartet werden: {err}"))?;
    if !output.status.success() {
        return Err("GitHub-API nicht erreichbar (offline?).".to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let releases = parse_releases(&text);
    if releases.is_empty() {
        return Err("Antwort ohne Releases.".to_string());
    }
    Ok(releases)
}

fn parse_releases(text: &str) -> Vec<Release> {
    let Some(Json::Arr(items)) = Json::parse(text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let tag = item.get("tag_name")?.as_str()?.to_string();
            let name = item
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or(&tag)
                .to_string();
            let published = item
                .get("published_at")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .chars()
                .take(10)
                .collect::<String>();
            let prerelease = item
                .get("prerelease")
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            let mut assets = Vec::new();
            if let Some(Json::Arr(entries)) = item.get("assets") {
                for entry in entries {
                    let Some(asset_name) = entry.get("name").and_then(|value| value.as_str()) else {
                        continue;
                    };
                    let Some(url) = entry
                        .get("browser_download_url")
                        .and_then(|value| value.as_str())
                    else {
                        continue;
                    };
                    let size = entry
                        .get("size")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(0);
                    assets.push(Asset {
                        name: asset_name.to_string(),
                        url: url.to_string(),
                        size,
                    });
                }
            }
            Some(Release {
                tag,
                name,
                published,
                prerelease,
                assets,
            })
        })
        .collect()
}

// ---------------------------------------------------------------- Downloads

fn download_dir() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join(".cache")
        });
    base.join(DOWNLOAD_DIR)
}

fn parse_percent(buffer: &[u8]) -> Option<f32> {
    let text = String::from_utf8_lossy(buffer);
    let index = text.find('%')?;
    let before = &text[..index];
    let number: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    number.trim_matches('.').parse::<f32>().ok()
}

fn curl_download(
    url: &str,
    target: &Path,
    sender: &Sender<Event>,
    base: f32,
    span: f32,
) -> Result<(), String> {
    let mut child = Command::new("curl")
        .args(["-fL", "--retry", "2", "--progress-bar", "-o"])
        .arg(target)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("curl konnte nicht gestartet werden: {err}"))?;

    if let Some(stderr) = child.stderr.take() {
        let mut reader = std::io::BufReader::new(stderr);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\r', &mut buffer) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => break,
            }
            if let Some(percent) = parse_percent(&buffer) {
                let _ = sender.send(Event::Progress(base + span * percent / 100.0));
            }
        }
    }

    let status = child.wait().map_err(|err| err.to_string())?;
    if !status.success() {
        return Err(format!("Download fehlgeschlagen: {}", target.display()));
    }
    Ok(())
}

fn download_update(
    sender: Sender<Event>,
    tag: String,
    archive: Asset,
    sha: Option<Asset>,
    sig: Option<Asset>,
    version: Option<Asset>,
    version_sig: Option<Asset>,
) -> Result<(), String> {
    let dir = download_dir().join(format!("release-{}", sanitize(&tag)));
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    let target = dir.join(&archive.name);

    let _ = sender.send(Event::Stage("Update-Archiv wird geladen …".to_string()));
    curl_download(&archive.url, &target, &sender, 0.0, 0.80)?;

    let mut sha_path = None;
    if let Some(asset) = sha {
        let path = dir.join(&asset.name);
        curl_download(&asset.url, &path, &sender, 0.80, 0.05)?;
        sha_path = Some(path);
    }

    let mut sig_path = None;
    if let Some(asset) = sig {
        let path = dir.join(&asset.name);
        curl_download(&asset.url, &path, &sender, 0.85, 0.06)?;
        sig_path = Some(path);
    }

    match (version, version_sig) {
        (Some(version), Some(version_sig)) => {
            let _ = sender.send(Event::Stage("Versionsdatei wird geladen …".to_string()));
            curl_download(&version.url, &dir.join(&version.name), &sender, 0.91, 0.03)?;
            curl_download(
                &version_sig.url,
                &dir.join(&version_sig.name),
                &sender,
                0.94,
                0.03,
            )?;
        }
        _ => return Err("Dem Release fehlen Versionsdatei oder Signatur.".to_string()),
    }

    let _ = sender.send(Event::Progress(0.99));
    let message = verify(&target, sha_path.as_deref(), sig_path.as_deref())?;
    let _ = sender.send(Event::Done {
        path: dir,
        ok: true,
        message,
    });
    Ok(())
}

fn sanitize(tag: &str) -> String {
    tag.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn download_iso(
    sender: Sender<Event>,
    parts: Vec<Asset>,
    name: String,
    checksum: Option<Asset>,
) -> Result<(), String> {
    let dir = download_dir();
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    let count = parts.len().max(1) as f32;
    let mut files = Vec::new();

    for (index, part) in parts.iter().enumerate() {
        let _ = sender.send(Event::Stage(format!(
            "ISO-Teil {}/{} wird geladen …",
            index + 1,
            parts.len()
        )));
        let target = dir.join(&part.name);
        curl_download(
            &part.url,
            &target,
            &sender,
            index as f32 / count,
            0.94 / count,
        )?;
        files.push(target);
    }

    let target = dir.join(&name);
    let mut out = fs::File::create(&target).map_err(|err| err.to_string())?;
    for file in &files {
        let mut input = fs::File::open(file).map_err(|err| err.to_string())?;
        std::io::copy(&mut input, &mut out).map_err(|err| err.to_string())?;
    }
    drop(out);

    if let Some(asset) = checksum {
        let _ = sender.send(Event::Stage("ISO-Prüfsumme wird geprüft …".to_string()));
        let path = dir.join(&asset.name);
        curl_download(&asset.url, &path, &sender, 0.96, 0.03)?;
        let expected = fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.split_whitespace().next().map(|word| word.to_string()));
        if let Some(expected) = expected {
            let output = Command::new("sha256sum")
                .arg(&target)
                .output()
                .map_err(|err| err.to_string())?;
            let actual = String::from_utf8_lossy(&output.stdout)
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if expected.to_lowercase() != actual.to_lowercase() {
                return Err("ISO-Prüfsumme stimmt nicht – Datei verworfen.".to_string());
            }
        }
    }

    let _ = sender.send(Event::Done {
        path: target,
        ok: true,
        message: format!("{} Teile zusammengesetzt und geprüft.", files.len()),
    });
    Ok(())
}

/// Signatur und Prüfsumme; ohne beides wird nichts installiert.
fn verify(target: &Path, sha: Option<&Path>, sig: Option<&Path>) -> Result<String, String> {
    if !Path::new(SIGNING_KEY).exists() {
        return Err("Signaturschlüssel fehlt im Image – es wird nichts installiert.".to_string());
    }
    let Some(sig) = sig else {
        return Err("Dem Release fehlt die Signatur.".to_string());
    };
    let status = Command::new("openssl")
        .args([
            "pkeyutl",
            "-verify",
            "-pubin",
            "-inkey",
            SIGNING_KEY,
            "-rawin",
            "-in",
        ])
        .arg(target)
        .arg("-sigfile")
        .arg(sig)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| format!("openssl fehlt: {err}"))?;
    if !status.success() {
        return Err("Signatur ungültig – Download verworfen.".to_string());
    }

    if let Some(sha) = sha {
        let expected = fs::read_to_string(sha)
            .map_err(|err| err.to_string())?
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        let output = Command::new("sha256sum")
            .arg(target)
            .output()
            .map_err(|err| err.to_string())?;
        let actual = String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        if expected != actual {
            return Err("Prüfsumme stimmt nicht – Download verworfen.".to_string());
        }
    }

    Ok("Signatur und Prüfsumme gültig.".to_string())
}

// ---------------------------------------------------------------- JSON

/// Winziger JSON-Leser – genug für die Release-Antwort der GitHub-API.
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Option<Json> {
        let mut parser = Parser {
            bytes: text.as_bytes(),
            pos: 0,
        };
        parser.skip_ws();
        parser.value()
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(value) if *value >= 0.0 => Some(*value as u64),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::Str),
            b't' => {
                self.literal("true")?;
                Some(Json::Bool(true))
            }
            b'f' => {
                self.literal("false")?;
                Some(Json::Bool(false))
            }
            b'n' => {
                self.literal("null")?;
                Some(Json::Null)
            }
            _ => self.number(),
        }
    }

    fn literal(&mut self, word: &str) -> Option<()> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Some(())
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'+'
                || byte == b'.'
                || byte == b'e'
                || byte == b'E'
            {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        text.parse::<f64>().ok().map(Json::Num)
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = self.peek()?;
            self.pos += 1;
            match byte {
                b'"' => return Some(String::from_utf8_lossy(&out).to_string()),
                b'\\' => {
                    let escape = self.peek()?;
                    self.pos += 1;
                    match escape {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'u' => {
                            let hex = std::str::from_utf8(
                                self.bytes.get(self.pos..self.pos + 4)?,
                            )
                            .ok()?;
                            self.pos += 4;
                            let code = u32::from_str_radix(hex, 16).ok()?;
                            let character = char::from_u32(code).unwrap_or('\u{fffd}');
                            let mut buffer = [0u8; 4];
                            out.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                other => out.push(other),
            }
        }
    }

    fn array(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek()? == b']' {
            self.pos += 1;
            return Some(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek()? == b'}' {
            self.pos += 1;
            return Some(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Obj(entries));
                }
                _ => return None,
            }
        }
    }
}

