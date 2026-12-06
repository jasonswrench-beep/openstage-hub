// SPDX-License-Identifier: Apache-2.0
//! The suite catalog: one small signed file that says which apps exist, where each one's installer is, and its SHA-256. The hub reads it instead
//! of asking GitHub about each app (docs/catalog.md has the format and why). A catalog is used only when its signature checks against the public
//! half of the hub key built into the brand file, and every address and value in it is checked before anything is downloaded.

use crate::version;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

/// The catalog format this hub reads. A catalog with a higher number also carries a minimumHubVersion this hub does not meet.
pub const FORMAT: u32 = 1;
/// The most a catalog may be. Today's is a few kilobytes.
pub const MOST_BYTES: usize = 512 * 1024;
/// The most one app's icon may be, once decoded. The suite's icons are a few kilobytes of SVG.
pub const MOST_ICON_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub format: u32,
    /// When the catalog script wrote it (UTC, 2026-11-15T18:04:00Z). A catalog older than the one kept on disk is refused, so an old signed
    /// catalog cannot be replayed to offer older installers.
    pub generated: String,
    #[serde(default)]
    pub minimum_hub_version: Option<String>,
    #[serde(default)]
    pub hub: Option<Release>,
    #[serde(default)]
    pub apps: Vec<App>,
    #[serde(default)]
    pub web: Vec<WebLink>,
    #[serde(default)]
    pub coming_soon: Vec<ComingSoon>,
    /// Optional add-ons that other apps use (the GPU Voice Pack), shown in a section of their own and only on a computer they suit. Hubs
    /// before 1.0.2 do not read this list, so they never show an add-on.
    #[serde(default)]
    pub add_ons: Vec<App>,
    /// The hub's own Mac release, which a Mac hub updates itself from. Windows hubs do not read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub_mac: Option<MacRelease>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub id: String,
    pub name: String,
    pub mark: Mark,
    #[serde(default)]
    pub description: String,
    /// owner/name on GitHub.
    pub repository: String,
    /// The name Windows lists in installed apps (DisplayName in the per-user uninstall list).
    pub installed_as: String,
    /// The program's file name inside its install folder. An add-on has none.
    #[serde(default)]
    pub program_file: String,
    /// The installer's switches for an install that asks no questions but shows its own progress bar.
    pub quiet_switch: Vec<String>,
    /// The uninstaller's switches for an uninstall that asks no questions. Those in Windows' own list are never used.
    #[serde(default = "default_uninstall_switch")]
    pub quiet_uninstall_switch: Vec<String>,
    pub expected_signer: String,
    #[serde(default)]
    pub stable: Option<Release>,
    #[serde(default)]
    pub preview: Option<Release>,
    #[serde(default)]
    pub extras: Vec<Extra>,
    #[serde(default)]
    pub minimum_hub_version: Option<String>,
    /// Only for an entry of the catalog's add-ons list: what makes it an add-on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_on: Option<AddOn>,
    /// The app on a Mac: how it is known there and its Mac releases. An app without it, or without a Mac release, shows as Coming soon on a
    /// Mac. Windows hubs do not read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<MacApp>,
}

/// An app on a Mac (Apple silicon).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MacApp {
    /// Its bundle identifier (org.openstage.assess): the installed app must have it, and Apple's signature check requires it.
    pub bundle_id: String,
    /// The app's folder name in Applications ("OpenAssess.app").
    pub app_name: String,
    #[serde(default)]
    pub stable: Option<MacRelease>,
    #[serde(default)]
    pub preview: Option<MacRelease>,
}

/// One Mac release: its disk image (.dmg) on the app's own GitHub releases, and the image's SHA-256.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MacRelease {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub release_page: String,
}

impl MacRelease {
    /// As a release the rest of the hub reads. On a Mac the installed version is the app's own short version, its three numbers.
    pub fn as_release(&self) -> Release {
        Release {
            version: self.version.clone(),
            windows_version: self.version.split(['-', '+']).next().unwrap_or_default().to_string(),
            url: self.url.clone(),
            sha256: self.sha256.clone(),
            size: self.size,
            release_page: self.release_page.clone(),
        }
    }
}

fn default_uninstall_switch() -> Vec<String> {
    vec!["/S".into()]
}

/// What an add-on has instead of a program: the graphics it needs, the folder its version file is in, and the apps that use it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AddOn {
    /// Shown only when one of the computer's graphics adapters has this PCI vendor number (four hex digits, "10DE"): the graphics cards the
    /// add-on is built for.
    pub requires_gpu_vendor: String,
    /// Its folder under %ProgramData% ("GPU Voice Pack"), whose version.json says which release is installed.
    pub program_data_folder: String,
    /// The apps that use it. None of them may be open while it is installed, updated or removed; the hub waits, and never closes one.
    #[serde(default)]
    pub used_by: Vec<UsedBy>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsedBy {
    pub name: String,
    /// The name Windows lists the app as, so its install folder is known.
    pub installed_as: String,
    pub program_file: String,
}

/// The most apps one add-on may name as using it.
pub const MOST_USED_BY: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    pub letters: String,
    pub color: String,
    /// The app's own icon, as a data: address of an SVG or PNG picture carried inside the signed catalog (so it needs no download and works
    /// offline). The window shows it in place of the round mark; without one, the letters and colour are shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// An icon is a data: address of an SVG or PNG picture, in base64, no larger than MOST_ICON_BYTES. The window shows it as an image, which can
/// run no script and load nothing from the network.
pub fn icon_ok(icon: &str) -> bool {
    let data = icon.strip_prefix("data:image/svg+xml;base64,").or_else(|| icon.strip_prefix("data:image/png;base64,"));
    let Some(data) = data else { return false };
    data.len() <= MOST_ICON_BYTES * 4 / 3 + 4
        && base64::engine::general_purpose::STANDARD.decode(data).is_ok_and(|bytes| !bytes.is_empty() && bytes.len() <= MOST_ICON_BYTES)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    /// What Windows' installed apps list shows once this release is installed (0.2.0 for 0.2.0-alpha.4).
    pub windows_version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub release_page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub file_name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WebLink {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComingSoon {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The app's own mark, when it has one already (an app still being made, such as OpenStage Studio).
    #[serde(default)]
    pub mark: Option<Mark>,
}

/// Checks the signature (Ed25519 over the exact bytes of the file; the signature file holds it in base64) with the built-in public key.
pub fn verify_signature(public_key_b64: &str, bytes: &[u8], signature_text: &str) -> Result<(), String> {
    let engine = base64::engine::general_purpose::STANDARD;
    let key: [u8; 32] = engine
        .decode(public_key_b64.trim())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or("This copy of the hub has no catalog key built in, so it cannot trust any catalog.")?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "The catalog key built into this hub is not a valid key.")?;
    let sig: [u8; 64] = engine
        .decode(signature_text.trim())
        .ok()
        .and_then(|s| s.try_into().ok())
        .ok_or("The catalog's signature file could not be read, so the catalog was not used.")?;
    key.verify_strict(bytes, &Signature::from_bytes(&sig))
        .map_err(|_| "The catalog's signature did not match, so the catalog was not used.".to_string())
}

/// Whether any of the built-in keys (the hub key, and the owner's offline backup key) signed these exact bytes.
pub fn verify_any(public_keys_b64: &[String], bytes: &[u8], signature_text: &str) -> Result<(), String> {
    let mut first = Err("This copy of the hub has no catalog key built in, so it cannot trust any catalog.".to_string());
    for (i, key) in public_keys_b64.iter().enumerate() {
        let one = verify_signature(key, bytes, signature_text);
        if one.is_ok() {
            return one;
        }
        if i == 0 {
            first = one;
        }
    }
    first
}

/// Refuses a catalog older than the newest one published when this hub was built, so an old signed catalog cannot be replayed even to a hub
/// that has kept none yet. (`generated` is always 2026-11-15T18:04:00Z, so the two compare as text.)
pub fn check_floor(catalog: &Catalog, minimum: &str) -> Result<(), String> {
    if catalog.generated.as_str() < minimum {
        return Err("The catalog is older than this hub, so it was not used.".into());
    }
    Ok(())
}

/// Reads a catalog whose signature has already been checked, and checks every value the hub will act on.
pub fn parse(bytes: &[u8]) -> Result<Catalog, String> {
    if bytes.len() > MOST_BYTES {
        return Err("The catalog was larger than expected, so it was not used.".into());
    }
    let catalog: Catalog = serde_json::from_slice(bytes).map_err(|_| "The catalog could not be read.".to_string())?;
    validate(&catalog)?;
    Ok(catalog)
}

/// Every app's id, name and mark, every address and every checksum: an address must be on GitHub, in that app's own repository's releases.
pub fn validate(c: &Catalog) -> Result<(), String> {
    let bad = |what: String| Err(format!("The catalog has a problem ({what}), so it was not used."));
    if !utc_stamp(&c.generated) {
        return bad("its date".into());
    }
    if let Some(min) = &c.minimum_hub_version {
        if version::key(min).is_none() {
            return bad("its minimum hub version".into());
        }
    }
    if let Some(hub) = &c.hub {
        check_release(hub, &crate::brand::brand().repository).or_else(|w| bad(format!("the hub's own release: {w}")))?;
    }
    if let Some(hub) = &c.hub_mac {
        check_mac_release(hub, &crate::brand::brand().repository).or_else(|w| bad(format!("the hub's own Mac release: {w}")))?;
    }
    // An app and an add-on never share an id: every command finds what it acts on by id alone.
    let mut ids = std::collections::HashSet::new();
    for app in &c.apps {
        check_entry(app, false, &mut ids).or_else(bad)?;
    }
    for add_on in &c.add_ons {
        check_entry(add_on, true, &mut ids).or_else(bad)?;
    }
    for s in &c.coming_soon {
        if !plain_id(&s.id) || s.mark.as_ref().is_some_and(|m| !hex_color(&m.color) || m.letters.chars().count() > 2 || m.icon.as_deref().is_some_and(|i| !icon_ok(i))) {
            return bad(format!("coming soon {:?}", s.id));
        }
    }
    for w in &c.web {
        if !plain_id(&w.id) || !w.url.starts_with("https://") || w.url.contains(char::is_whitespace) || w.url.len() > 400 {
            return bad(format!("web link {:?}", w.id));
        }
    }
    Ok(())
}

/// One entry of the apps list (`add_on` false) or of the add-ons list (true), or what is wrong with it.
fn check_entry(app: &App, add_on: bool, ids: &mut std::collections::HashSet<String>) -> Result<(), String> {
    if !plain_id(&app.id) || !ids.insert(app.id.clone()) {
        return Err(format!("{} id {:?}", if add_on { "add-on" } else { "app" }, app.id));
    }
    let what = |w: &str| format!("{}: {w}", app.id);
    if app.name.trim().is_empty() || app.installed_as.trim().is_empty() {
        return Err(what("its name"));
    }
    if !plain_repository(&app.repository) {
        return Err(what("its repository"));
    }
    // The trust anchors are in the program, not the catalog: a stolen catalog key alone cannot make the hub run someone else's file.
    if !crate::brand::brand().owns(&app.repository) {
        return Err(what("its repository's owner"));
    }
    match (&app.add_on, add_on) {
        (None, false) if plain_program_file(&app.program_file) => {}
        (Some(facts), true) if app.program_file.is_empty() && app.extras.is_empty() => check_add_on(facts).map_err(|w| what(&w))?,
        _ => return Err(what(if add_on { "what makes it an add-on" } else { "its program file" })),
    }
    if app.quiet_switch.is_empty() || !app.quiet_switch.iter().chain(&app.quiet_uninstall_switch).all(|s| plain_switch(s)) {
        return Err(what("its installer switches"));
    }
    if !app.expected_signer.trim().eq_ignore_ascii_case(crate::brand::brand().expected_signer.trim()) {
        return Err(what("its signer"));
    }
    if !(1..=2).contains(&app.mark.letters.chars().count()) || !app.mark.letters.chars().all(|ch| ch.is_alphanumeric()) || !hex_color(&app.mark.color) {
        return Err(what("its mark"));
    }
    if app.mark.icon.as_deref().is_some_and(|i| !icon_ok(i)) {
        return Err(what("its icon"));
    }
    if let Some(min) = &app.minimum_hub_version {
        if version::key(min).is_none() {
            return Err(what("its minimum hub version"));
        }
    }
    for r in app.stable.iter().chain(app.preview.iter()) {
        check_release(r, &app.repository).map_err(|w| what(&w))?;
    }
    if app.stable.as_ref().is_some_and(|s| version::is_preview(&s.version)) {
        return Err(what("its stable release is a preview"));
    }
    for x in &app.extras {
        if !in_releases(&x.url, &app.repository) || !sha256_text(&x.sha256) || !plain_file_name(&x.file_name) || x.size == 0 {
            return Err(what(&format!("the extra download {}", x.name)));
        }
    }
    if let Some(mac) = &app.mac {
        if add_on {
            return Err(what("a Mac release for an add-on"));
        }
        if !plain_bundle_id(&mac.bundle_id) {
            return Err(what("its Mac bundle identifier"));
        }
        if !plain_app_name(&mac.app_name) {
            return Err(what("its Mac app name"));
        }
        for r in mac.stable.iter().chain(mac.preview.iter()) {
            check_mac_release(r, &app.repository).map_err(|w| what(&format!("its Mac release: {w}")))?;
        }
        if mac.stable.as_ref().is_some_and(|s| version::is_preview(&s.version)) {
            return Err(what("its stable Mac release is a preview"));
        }
    }
    Ok(())
}

/// A Mac release: a disk image in the repository's own releases, a version, a checksum.
fn check_mac_release(r: &MacRelease, repository: &str) -> Result<(), String> {
    check_release(&r.as_release(), repository)?;
    if !r.url.to_ascii_lowercase().ends_with(".dmg") {
        return Err("a Mac download that is not a disk image".into());
    }
    Ok(())
}

/// A bundle identifier: words of letters, digits and hyphens, joined by dots, at least two of them (org.openstage.assess).
fn plain_bundle_id(s: &str) -> bool {
    s.len() <= 120 && s.split('.').count() >= 2 && s.split('.').all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// An app's folder name in Applications: a plain name ending in .app (OpenStage Guide.app).
fn plain_app_name(s: &str) -> bool {
    plain_file_name(s) && s.ends_with(".app") && s.len() > 4 && !s.contains("..")
}

/// The catalog as a Mac hub uses it, once it has been checked. Each app's Mac releases take the place of its Windows ones; an app with none
/// moves to Coming soon, with its mark. The add-ons are for Windows' graphics
/// cards and the extra downloads are Windows files, so neither is shown; the hub updates itself from its own Mac release.
pub fn for_this_os(mut c: Catalog) -> Catalog {
    let mut apps = Vec::new();
    let mut soon = Vec::new();
    for mut app in std::mem::take(&mut c.apps) {
        let mac = app.mac.clone().filter(|m| m.stable.is_some() || m.preview.is_some());
        match mac {
            Some(m) => {
                app.stable = m.stable.as_ref().map(MacRelease::as_release);
                app.preview = m.preview.as_ref().map(MacRelease::as_release);
                app.installed_as = m.app_name.clone();
                app.program_file = m.bundle_id.clone();
                app.extras.clear();
                apps.push(app);
            }
            None => soon.push(ComingSoon { id: app.id, name: app.name, description: app.description, mark: Some(app.mark) }),
        }
    }
    soon.extend(std::mem::take(&mut c.coming_soon));
    c.apps = apps;
    c.coming_soon = soon;
    c.add_ons.clear();
    c.hub = c.hub_mac.as_ref().map(MacRelease::as_release);
    c
}

/// An add-on's own facts: a maker's number, a plain folder name directly under %ProgramData%, and apps named as the apps list names them.
fn check_add_on(facts: &AddOn) -> Result<(), String> {
    if facts.requires_gpu_vendor.len() != 4 || !facts.requires_gpu_vendor.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("the graphics it needs".into());
    }
    let folder = &facts.program_data_folder;
    if !plain_file_name(folder) || folder.ends_with('.') || folder.ends_with(' ') || reserved_device_name(folder) {
        return Err("its folder".into());
    }
    if facts.used_by.len() > MOST_USED_BY
        || !facts.used_by.iter().all(|u| !u.name.trim().is_empty() && !u.installed_as.trim().is_empty() && plain_program_file(&u.program_file))
    {
        return Err("the apps that use it".into());
    }
    Ok(())
}

fn check_release(r: &Release, repository: &str) -> Result<(), String> {
    if version::key(&r.version).is_none() || version::key(&r.windows_version).is_none() {
        return Err("a version".into());
    }
    if !in_releases(&r.url, repository) {
        return Err("an installer address outside its repository's releases".into());
    }
    if !r.release_page.starts_with(&format!("https://github.com/{repository}/releases")) {
        return Err("a release page outside its repository".into());
    }
    if !sha256_text(&r.sha256) || r.size == 0 {
        return Err("a checksum or size".into());
    }
    Ok(())
}

/// https://github.com/<repository>/releases/download/<tag>/<file>, with nothing that could step out of that place.
pub fn in_releases(url: &str, repository: &str) -> bool {
    let Some(rest) = url.strip_prefix(&format!("https://github.com/{repository}/releases/download/")) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|p| !p.is_empty() && *p != "." && *p != ".." && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.+%".contains(&b)))
}

/// 2026-11-15T18:04:00Z and nothing else, so that dates compare as text.
fn utc_stamp(s: &str) -> bool {
    s.len() == 20
        && s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            10 => b == b'T',
            13 | 16 => b == b':',
            19 => b == b'Z',
            _ => b.is_ascii_digit(),
        })
}

fn plain_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn plain_repository(s: &str) -> bool {
    let mut parts = s.split('/');
    let ok = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p != "." && p != ".." && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

fn plain_file_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 120 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || " -_.+()".contains(c))
}

/// A name Windows keeps for a device (CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9), with or without an extension, in any case.
fn reserved_device_name(s: &str) -> bool {
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && (b'1'..=b'9').contains(&stem.as_bytes()[3]))
}

fn plain_program_file(s: &str) -> bool {
    plain_file_name(s) && s.to_ascii_lowercase().ends_with(".exe")
}

fn plain_switch(s: &str) -> bool {
    s.len() >= 2 && s.len() <= 40 && s.starts_with('/') && s[1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn sha256_text(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Which release the hub offers for an app.
///
/// - Previews on: the newer of the stable and the preview release.
/// - Previews off: the stable release; an app that has only a preview still has it offered (marked Preview).
/// - Previews turned off by the computer's policy file: stable only, and nothing when there is no stable release.
pub fn offer(app: &App, previews: bool, previews_allowed: bool) -> Option<&Release> {
    let stable = app.stable.as_ref();
    let preview = app.preview.as_ref();
    if !previews_allowed {
        return stable;
    }
    match (stable, preview) {
        (Some(s), Some(p)) if previews && version::newer(&p.version, &s.version) => Some(p),
        (Some(s), _) => Some(s),
        (None, p) => p,
    }
}

/// Whether the hub may use this catalog: one that needs a newer hub is shown only as the hub's update banner.
pub fn needs_newer_hub(c: &Catalog, hub_version: &str) -> bool {
    c.format > FORMAT || c.minimum_hub_version.as_deref().is_some_and(|m| version::newer(m, hub_version))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn release(repo: &str, v: &str) -> Release {
        Release {
            version: v.into(),
            windows_version: v.split('-').next().unwrap().into(),
            url: format!("https://github.com/{repo}/releases/download/v{v}/Setup.exe"),
            sha256: "ab".repeat(32),
            size: 10,
            release_page: format!("https://github.com/{repo}/releases/tag/v{v}"),
        }
    }

    pub fn app(id: &str, stable: Option<&str>, preview: Option<&str>) -> App {
        let repo = format!("{}/{id}", crate::brand::brand().allowed_owner);
        App {
            id: id.into(),
            name: format!("App {id}"),
            mark: Mark { letters: "ab".into(), color: "#6B5BD2".into(), icon: None },
            description: String::new(),
            repository: repo.clone(),
            installed_as: format!("App {id}"),
            program_file: format!("{id}.exe"),
            quiet_switch: vec!["/P".into()],
            quiet_uninstall_switch: vec!["/S".into()],
            expected_signer: crate::brand::brand().expected_signer.clone(),
            stable: stable.map(|v| release(&repo, v)),
            preview: preview.map(|v| release(&repo, v)),
            extras: vec![],
            minimum_hub_version: None,
            add_on: None,
            mac: None,
        }
    }

    pub fn mac_release(repo: &str, v: &str) -> MacRelease {
        MacRelease {
            version: v.into(),
            url: format!("https://github.com/{repo}/releases/download/v{v}/App-{v}-mac-apple-silicon.dmg"),
            sha256: "cd".repeat(32),
            size: 20,
            release_page: format!("https://github.com/{repo}/releases/tag/v{v}"),
        }
    }

    /// An app with a Mac release beside its Windows one.
    pub fn mac_app(id: &str, stable: Option<&str>, preview: Option<&str>) -> App {
        let mut a = app(id, Some("9.0.0"), None);
        let repo = a.repository.clone();
        a.mac = Some(MacApp {
            bundle_id: format!("org.example.{id}"),
            app_name: format!("App {id}.app"),
            stable: stable.map(|v| mac_release(&repo, v)),
            preview: preview.map(|v| mac_release(&repo, v)),
        });
        a
    }

    /// An add-on as the catalog has it: used by two apps, in a folder under %ProgramData%, for one maker's graphics.
    pub fn add_on(id: &str, stable: Option<&str>) -> App {
        let mut a = app(id, stable, None);
        a.program_file = String::new();
        a.add_on = Some(AddOn {
            requires_gpu_vendor: "10DE".into(),
            program_data_folder: "GPU Voice Pack".into(),
            used_by: vec![
                UsedBy { name: "App a".into(), installed_as: "App a".into(), program_file: "a.exe".into() },
                UsedBy { name: "App b".into(), installed_as: "App b".into(), program_file: "b.exe".into() },
            ],
        });
        a
    }

    pub fn catalog(apps: Vec<App>) -> Catalog {
        Catalog {
            format: 1,
            generated: "2026-11-15T18:04:00Z".into(),
            minimum_hub_version: None,
            hub: None,
            apps,
            web: vec![],
            coming_soon: vec![],
            add_ons: vec![],
            hub_mac: None,
        }
    }

    #[test]
    fn a_mac_entry_is_checked_and_a_catalog_without_one_still_reads() {
        let good = catalog(vec![mac_app("openassess", Some("1.0.2"), None), app("author", Some("1.0.1"), None)]);
        assert_eq!(validate(&good), Ok(()));
        assert_eq!(parse(&serde_json::to_vec(&good).unwrap()).unwrap(), good);
        // What a Windows hub before the Mac fields reads: nothing it does not know is required, and the fields are left out when empty.
        assert!(!String::from_utf8(serde_json::to_vec(&catalog(vec![app("x", Some("1.0.0"), None)])).unwrap()).unwrap().contains("mac"));
        let spoil = |f: &dyn Fn(&mut MacApp)| {
            let mut c = good.clone();
            f(c.apps[0].mac.as_mut().unwrap());
            validate(&c).is_err()
        };
        let owner = crate::brand::brand().allowed_owner.clone();
        assert!(spoil(&|m| m.stable.as_mut().unwrap().url = format!("https://github.com/{owner}/other/releases/download/v1/App.dmg")));
        assert!(spoil(&|m| m.stable.as_mut().unwrap().url = m.stable.as_ref().unwrap().url.replace(".dmg", ".zip")), "a disk image only");
        assert!(spoil(&|m| m.stable.as_mut().unwrap().sha256 = "no".into()));
        assert!(spoil(&|m| m.stable.as_mut().unwrap().version = "1.1.0-beta.1".into()), "a stable release must not be a preview");
        for bad in ["", "single", "org..x", "org.x;rm", "org.x y", "\"org.x\""] {
            assert!(spoil(&|m| m.bundle_id = bad.into()), "{bad:?}");
        }
        for bad in ["", "App", ".app", "../App.app", "A/B.app", "App.app/..", "App.exe", ".hidden.app"] {
            assert!(spoil(&|m| m.app_name = bad.into()), "{bad:?}");
        }
        let mut hub = good.clone();
        hub.hub_mac = Some(mac_release(&crate::brand::brand().repository, "1.1.0"));
        assert_eq!(validate(&hub), Ok(()));
        hub.hub_mac = Some(mac_release("someone/hub", "1.1.0"));
        assert!(validate(&hub).is_err(), "the hub's own Mac release comes from its own repository");
    }

    #[test]
    fn on_a_mac_apps_without_a_mac_release_are_coming_soon_and_the_rest_use_their_mac_release() {
        let mut c = catalog(vec![
            mac_app("openassess", Some("1.0.2"), None),
            app("author", Some("1.0.1"), None),
            mac_app("guide", None, Some("1.1.0-beta.1")),
            mac_app("empty", None, None),
        ]);
        c.coming_soon.push(ComingSoon { id: "studio".into(), name: "Studio".into(), description: String::new(), mark: None });
        c.add_ons.push(add_on("gpu-voice-pack", Some("1.0.0")));
        c.hub = Some(release(&crate::brand::brand().repository, "1.0.2"));
        c.hub_mac = Some(mac_release(&crate::brand::brand().repository, "1.1.0"));

        let mac = for_this_os(c.clone());
        assert_eq!(mac.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["openassess", "guide"]);
        let assess = &mac.apps[0];
        assert_eq!(assess.stable.as_ref().unwrap().url, c.apps[0].mac.as_ref().unwrap().stable.as_ref().unwrap().url);
        assert_eq!(assess.installed_as, "App openassess.app");
        assert_eq!(assess.program_file, "org.example.openassess");
        assert_eq!(mac.apps[1].preview.as_ref().unwrap().windows_version, "1.1.0", "the three numbers a Mac app shows as its version");
        assert_eq!(mac.coming_soon.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["author", "empty", "studio"]);
        assert_eq!(mac.coming_soon[0].mark.as_ref(), Some(&c.apps[1].mark), "with its own mark");
        assert!(mac.add_ons.is_empty());
        assert_eq!(mac.hub.unwrap().version, "1.1.0", "the hub's own Mac release, never its Windows one");
        // No Mac release of the hub: no update is offered.
        c.hub_mac = None;
        assert!(for_this_os(c).hub.is_none());
    }

    #[test]
    fn previews_on_offers_the_newer_previews_off_offers_stable_unless_there_is_none() {
        let both = app("a", Some("0.1.1"), Some("0.2.0-alpha.4"));
        assert_eq!(offer(&both, true, true).unwrap().version, "0.2.0-alpha.4");
        assert_eq!(offer(&both, false, true).unwrap().version, "0.1.1");
        let older_preview = app("b", Some("0.2.0"), Some("0.2.0-alpha.4"));
        assert_eq!(offer(&older_preview, true, true).unwrap().version, "0.2.0", "a stable release that passed the preview wins");
        let only_preview = app("c", None, Some("0.1.0-alpha.5"));
        assert_eq!(offer(&only_preview, false, true).unwrap().version, "0.1.0-alpha.5", "still offered, marked Preview");
        assert!(offer(&only_preview, true, false).is_none(), "the computer's policy turned previews off");
        assert_eq!(offer(&both, true, false).unwrap().version, "0.1.1");
    }

    #[test]
    fn a_good_catalog_passes_and_each_kind_of_bad_value_is_refused() {
        let good = catalog(vec![app("openexplainer", Some("0.1.1"), Some("0.2.0-alpha.4"))]);
        assert_eq!(validate(&good), Ok(()));
        let bytes = serde_json::to_vec(&good).unwrap();
        assert_eq!(parse(&bytes).unwrap(), good);

        let spoil = |f: &dyn Fn(&mut App)| {
            let mut c = good.clone();
            f(&mut c.apps[0]);
            validate(&c).is_err()
        };
        assert!(spoil(&|a| a.stable.as_mut().unwrap().url = "https://example.org/Setup.exe".into()));
        let repo = good.apps[0].repository.clone();
        let owner = crate::brand::brand().allowed_owner.clone();
        assert!(spoil(&|a| a.stable.as_mut().unwrap().url = format!("https://github.com/{owner}/other/releases/download/v1/Setup.exe")));
        assert!(spoil(&|a| a.stable.as_mut().unwrap().url = format!("https://github.com/{repo}/releases/download/v1/../x/Setup.exe")));
        assert!(spoil(&|a| a.stable.as_mut().unwrap().url = format!("http://github.com/{repo}/releases/download/v1/Setup.exe")));
        assert!(spoil(&|a| a.stable.as_mut().unwrap().sha256 = "xyz".into()));
        assert!(spoil(&|a| a.stable.as_mut().unwrap().version = "0.2.0-alpha.1".into()), "a stable release must not be a preview");
        assert!(spoil(&|a| a.program_file = "..\\cmd.exe".into()));
        assert!(spoil(&|a| a.program_file = "notes.txt".into()));
        assert!(spoil(&|a| a.quiet_switch = vec!["/D=C:\\Windows".into()]));
        assert!(spoil(&|a| a.quiet_switch = vec!["& calc".into()]));
        assert!(spoil(&|a| a.quiet_switch = vec![]));
        assert!(spoil(&|a| a.id = "Bad Id".into()));
        assert!(spoil(&|a| a.mark.color = "red".into()));
        assert!(spoil(&|a| a.mark.icon = Some("https://example.org/icon.svg".into())), "an icon is carried in the catalog, never fetched");
        assert!(spoil(&|a| a.mark.icon = Some("data:text/html;base64,PGgxPmhpPC9oMT4=".into())), "only SVG or PNG pictures");
        assert!(spoil(&|a| a.mark.icon = Some("data:image/svg+xml;base64,not base64!".into())));
        assert!(spoil(&|a| a.mark.icon = Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(vec![0u8; MOST_ICON_BYTES + 1])))));
        assert!(spoil(&|a| a.repository = "a/b/c".into()));
        let mut with_icon = good.clone();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><circle cx="4" cy="4" r="4"/></svg>"#;
        with_icon.apps[0].mark.icon = Some(format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(svg)));
        assert!(validate(&with_icon).is_ok(), "a small SVG icon is accepted");
        let mut twice = good.clone();
        twice.apps.push(twice.apps[0].clone());
        assert!(validate(&twice).is_err(), "two apps with one id");
        let mut web = good.clone();
        web.web.push(WebLink { id: "site".into(), name: "Site".into(), description: String::new(), url: "javascript:alert(1)".into() });
        assert!(validate(&web).is_err());
    }

    #[test]
    fn an_add_on_is_checked_as_an_app_is_and_its_own_facts_too() {
        let mut good = catalog(vec![app("prismqda", Some("0.1.1"), None)]);
        good.add_ons.push(add_on("gpu-voice-pack", Some("1.0.0")));
        assert_eq!(validate(&good), Ok(()));
        assert_eq!(parse(&serde_json::to_vec(&good).unwrap()).unwrap(), good);
        // A catalog from before add-ons existed still reads, with none.
        assert!(parse(br#"{"format":1,"generated":"2026-11-15T18:04:00Z"}"#).unwrap().add_ons.is_empty());

        let spoil = |f: &dyn Fn(&mut App)| {
            let mut c = good.clone();
            f(&mut c.add_ons[0]);
            validate(&c).is_err()
        };
        let facts = |f: &dyn Fn(&mut AddOn)| spoil(&|a| f(a.add_on.as_mut().unwrap()));
        // The same rules as an app's: its own repository's releases, the brand's owner and signer.
        assert!(spoil(&|a| a.stable.as_mut().unwrap().url = "https://example.org/Setup.exe".into()));
        assert!(spoil(&|a| a.repository = "someone/gpu-voice-pack".into()));
        assert!(spoil(&|a| a.expected_signer = "Someone Else".into()));
        assert!(spoil(&|a| a.quiet_switch = vec!["& calc".into()]));
        // And its own: no program, no extras, a maker's number, a plain folder name, plain program files for the apps that use it.
        assert!(spoil(&|a| a.add_on = None));
        assert!(spoil(&|a| a.program_file = "pack.exe".into()));
        assert!(spoil(&|a| a.extras.push(Extra { name: "x".into(), description: String::new(), file_name: "x.zip".into(), url: String::new(), sha256: "ab".repeat(32), size: 1 })));
        assert!(facts(&|f| f.requires_gpu_vendor = "GPU1".into()));
        assert!(facts(&|f| f.requires_gpu_vendor = "10DE0".into()));
        for folder in ["", "..", "..\\Windows", "a/b", "C:\\x", ".hidden", "trailing.", "trailing ", "CON", "nul", "Aux.txt", "com1", "LPT9.json", "prn .x"] {
            assert!(facts(&|f| f.program_data_folder = folder.into()), "{folder:?}");
        }
        assert!(facts(&|f| f.used_by[0].program_file = "..\\cmd.exe".into()));
        assert!(facts(&|f| f.used_by[0].installed_as = " ".into()));
        for fine in ["GPU Voice Pack", "CONSOLE", "COM10", "LPT0", "Nullable"] {
            assert!(!facts(&|f| f.program_data_folder = fine.into()), "{fine:?} is not a device name");
        }
        assert!(facts(&|f| f.used_by = vec![f.used_by[0].clone(); MOST_USED_BY + 1]));
        // An app entry may not be an add-on, and an add-on may not share an app's id.
        let mut mixed = good.clone();
        mixed.apps[0].add_on = good.add_ons[0].add_on.clone();
        assert!(validate(&mixed).is_err());
        let mut clash = good.clone();
        clash.add_ons[0].id = "prismqda".into();
        assert!(validate(&clash).is_err());
    }

    #[test]
    fn a_catalog_cannot_name_another_owner_or_another_signer() {
        let refused = |c: &Catalog, what: &str| {
            let why = validate(c).unwrap_err();
            assert!(why.contains(what), "{why}");
        };
        // Everything else about the app is consistent, as a catalog signed with a stolen key could make it.
        let mut foreign = catalog(vec![app("x", Some("0.1.1"), None)]);
        let repo = "someone/x".to_string();
        foreign.apps[0].repository = repo.clone();
        foreign.apps[0].stable = Some(release(&repo, "0.1.1"));
        refused(&foreign, "owner");

        let mut signer = catalog(vec![app("x", Some("0.1.1"), None)]);
        signer.apps[0].expected_signer = "Someone Else".into();
        refused(&signer, "signer");
        signer.apps[0].expected_signer = String::new();
        refused(&signer, "signer");

        let mut hub = catalog(vec![]);
        hub.hub = Some(release("someone/hub", "9.9.9"));
        refused(&hub, "hub");

        // Capitals make no difference on GitHub, so they make none here.
        let mut capitals = catalog(vec![app("x", Some("0.1.1"), None)]);
        let repo = format!("{}/x", crate::brand::brand().allowed_owner.to_uppercase());
        capitals.apps[0].repository = repo.clone();
        capitals.apps[0].stable = Some(release(&repo, "0.1.1"));
        capitals.apps[0].expected_signer = crate::brand::brand().expected_signer.to_uppercase();
        assert_eq!(validate(&capitals), Ok(()));
    }

    #[test]
    fn a_catalog_older_than_the_hub_is_refused_and_a_date_must_be_a_date() {
        let mut c = catalog(vec![]);
        assert_eq!(check_floor(&c, ""), Ok(()));
        assert_eq!(check_floor(&c, "2026-11-15T18:04:00Z"), Ok(()), "the very catalog the hub was built with");
        assert!(check_floor(&c, "2026-11-15T18:04:01Z").is_err());
        assert!(check_floor(&c, "2027-01-01T00:00:00Z").is_err());
        for bad in ["2026-11-15 18:04:00Z", "2026-11-15T18:04:00+", "zzzz-zz-zzTzz:zz:zzZ", "2026-11-15T18:04:00ZZ", ""] {
            c.generated = bad.into();
            assert!(validate(&c).is_err(), "{bad}");
        }
        let floor = &crate::brand::brand().minimum_catalog_date;
        assert!(utc_stamp(floor), "brand.json's minimumCatalogDate must be a date: {floor}");
    }

    #[test]
    fn a_catalog_signed_with_the_backup_key_is_trusted_too_and_no_other() {
        use ed25519_dalek::{Signer, SigningKey};
        let engine = base64::engine::general_purpose::STANDARD;
        let keys: Vec<SigningKey> = [1u8, 2, 3].iter().map(|n| SigningKey::from_bytes(&[*n; 32])).collect();
        let public: Vec<String> = keys.iter().map(|k| engine.encode(k.verifying_key().to_bytes())).collect();
        let bytes = br#"{"format":1}"#;
        let signed_by = |n: usize| engine.encode(keys[n].sign(bytes).to_bytes());
        let pinned = [public[0].clone(), public[1].clone()];
        assert_eq!(verify_any(&pinned, bytes, &signed_by(0)), Ok(()), "the hub key");
        assert_eq!(verify_any(&pinned, bytes, &signed_by(1)), Ok(()), "the backup key");
        assert!(verify_any(&pinned, bytes, &signed_by(2)).is_err(), "a third key");
        assert!(verify_any(&pinned[..1], bytes, &signed_by(1)).is_err(), "a backup key this hub was not built with");
        assert!(verify_any(&[public[0].clone(), "not a key".into()], bytes, &signed_by(0)).is_ok());
        assert!(verify_any(&[], bytes, &signed_by(0)).unwrap_err().contains("no catalog key"));
        assert!(verify_any(&pinned, br#"{"format":2}"#, &signed_by(1)).is_err(), "changed bytes");
    }

    #[test]
    fn only_a_catalog_signed_with_the_built_in_key_is_trusted() {
        use ed25519_dalek::{Signer, SigningKey};
        let engine = base64::engine::general_purpose::STANDARD;
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = engine.encode(signing.verifying_key().to_bytes());
        let bytes = br#"{"format":1}"#.to_vec();
        let sig = engine.encode(signing.sign(&bytes).to_bytes());
        assert_eq!(verify_signature(&public, &bytes, &sig), Ok(()));
        assert_eq!(verify_signature(&public, &bytes, &format!("{sig}\r\n")), Ok(()), "a line ending after the signature is fine");
        let mut changed = bytes.clone();
        changed[3] ^= 1;
        assert!(verify_signature(&public, &changed, &sig).is_err(), "one changed byte");
        let other = engine.encode(SigningKey::from_bytes(&[8u8; 32]).verifying_key().to_bytes());
        assert!(verify_signature(&other, &bytes, &sig).is_err(), "another key");
        assert!(verify_signature("", &bytes, &sig).unwrap_err().contains("no catalog key"));
        assert!(verify_signature(&public, &bytes, "nonsense").is_err());
    }

    #[test]
    fn a_catalog_that_needs_a_newer_hub_is_recognised() {
        let mut c = catalog(vec![]);
        assert!(!needs_newer_hub(&c, "1.0.0"));
        c.minimum_hub_version = Some("1.1.0".into());
        assert!(needs_newer_hub(&c, "1.0.0"));
        assert!(!needs_newer_hub(&c, "1.1.0"));
        c.minimum_hub_version = None;
        c.format = 2;
        assert!(needs_newer_hub(&c, "9.0.0"));
    }
}
