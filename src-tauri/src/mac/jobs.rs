// SPDX-License-Identifier: Apache-2.0
//! Install and update on a Mac, in the same order as on Windows:
//! 1. download the app's disk image (.dmg) named in the catalog into the hub's own download folder (GitHub addresses only);
//! 2. check its SHA-256 against the catalog; a mismatch deletes it and stops;
//! 3. open the image (read-only, shown nowhere) and check the app inside it with the Mac's own checks: codesign says its signature is valid and
//!    whole and that it is the catalog's app (its bundle identifier) signed with a Developer ID of the brand's own Apple team, and Gatekeeper
//!    (spctl) accepts it, which means Apple notarized it. The team is in the program, never in the catalog;
//! 4. if the app is running, ask the person to close it and wait (the hub never closes an app itself);
//! 5. copy the app beside where it goes (ditto), check the copy the same way, then put it in place in one step: where the app already is, or
//!    else in Applications (the person's own ~/Applications when the computer's cannot be written to). No administrator is ever asked for;
//! 6. read the installed app's Info.plist back and confirm its bundle identifier and version, then delete the download.
//!
//! Remove moves the app to the Trash, so it can be put back. The hub's own update is the same checks on the hub's own image; the new hub takes
//! the old one's place and is opened once the old one has closed.

use super::{closed_and_my_turn, download_path, event, JobEvent, Report};
use crate::brand::brand;
use crate::catalog::{App, Release};
use crate::hub::Hub;
use crate::state::{self, Record};
use crate::system::{self, mac as macsys};
use crate::trust;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Steps 1 and 2: the disk image downloaded and its checksum checked, or why not. An image that fails is deleted.
fn fetch_image(id: &str, release: &Release, cancel: &AtomicBool, report: Report) -> Result<PathBuf, String> {
    std::fs::create_dir_all(state::downloads_dir()).map_err(|_| "The hub's download folder could not be made.".to_string())?;
    let file = download_path(id, &release.version, "dmg");
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut progress = |received: u64, _total: u64| {
        if last.elapsed() >= Duration::from_millis(200) || received == release.size {
            last = Instant::now();
            report(JobEvent { id: id.into(), stage: "downloading".into(), received, total: release.size, message: "Downloading".into() });
        }
    };
    report(JobEvent { id: id.into(), stage: "downloading".into(), received: 0, total: release.size, message: "Downloading".into() });
    crate::net::download(&release.url, &file, release.size, cancel, &mut progress).map_err(|e| e.words("disk image"))?;
    report(event(id, "checking", "Checking"));
    let matches = trust::sha256_file(&file).is_ok_and(|s| s.eq_ignore_ascii_case(&release.sha256));
    if !matches {
        let _ = std::fs::remove_file(&file);
        return Err("The download did not match its checksum, so nothing was installed.".into());
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&file);
        return Err("Cancelled. Nothing was installed.".into());
    }
    Ok(file)
}

/// The code requirement an app must meet: Apple's own chain, a Developer ID application certificate of the brand's team, and the expected
/// bundle identifier. Both values have been checked to be plain (catalog.rs and the brand's test), so neither can change what this says.
pub fn requirement(bundle_id: &str, team: &str) -> String {
    format!(
        "anchor apple generic and identifier \"{bundle_id}\" and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
         and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{team}\""
    )
}

/// Step 3 (and again on the copy): the app's signature is whole and valid, it is the expected app of the brand's own team, and Gatekeeper
/// accepts it. `what` names it in the words given back ("app", "new hub").
pub fn check_app(app: &Path, bundle_id: &str, what: &str) -> Result<(), String> {
    let team = brand().mac_team_id.trim();
    if team.is_empty() {
        return Err("This copy of the hub has no Apple team built in, so it cannot trust any app.".into());
    }
    let signed = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R"])
        .arg(format!("={}", requirement(bundle_id, team)))
        .arg(app)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "The Mac's signature check could not be run.".to_string())?;
    if !signed.success() {
        return Err(format!("The {what}'s signature is not valid, or it is not signed by the expected developer, so it was not trusted."));
    }
    let accepted = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--type", "execute"])
        .arg(app)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "The Mac's Gatekeeper check could not be run.".to_string())?;
    if !accepted.success() {
        return Err(format!("The Mac's Gatekeeper did not accept the {what} (it may not be notarized by Apple), so it was not trusted."));
    }
    Ok(())
}

/// A disk image opened read-only, at a folder of the hub's own, shown nowhere. It is closed when this is dropped.
struct Mounted {
    at: PathBuf,
}

impl Mounted {
    fn attach(image: &Path) -> Result<Mounted, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let at = state::downloads_dir().join(format!("opened-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&at).map_err(|_| "The hub's download folder could not be used.".to_string())?;
        let mut child = Command::new("/usr/bin/hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
            .arg(&at)
            .arg(image)
            .env("PAGER", "/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "The Mac could not open the disk image.".to_string())?;
        // The suite's images show the app's open-source licence and ask for it to be agreed to before they open. That licence asks nothing of
        // the person installing, so the hub answers it, as part of the install they chose.
        if let Some(mut input) = child.stdin.take() {
            use std::io::Write;
            let _ = input.write_all(b"Y\n");
        }
        let opened = child.wait().is_ok_and(|s| s.success());
        let mounted = Mounted { at };
        if !opened {
            return Err("The Mac could not open the disk image, so nothing was installed.".into());
        }
        Ok(mounted)
    }

    /// The app in the image: a folder of that name (not a link to one).
    fn app(&self, app_name: &str) -> Result<PathBuf, String> {
        let app = self.at.join(app_name);
        if std::fs::symlink_metadata(&app).is_ok_and(|m| m.is_dir()) {
            Ok(app)
        } else {
            Err(format!("The disk image does not have {app_name} in it, so nothing was installed."))
        }
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(&self.at).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let _ = std::fs::remove_dir(&self.at);
    }
}

/// Where a new app goes: the computer's Applications when the person can write to it, otherwise their own ~/Applications.
fn new_place(app_name: &str) -> Result<PathBuf, String> {
    let folders = macsys::app_folders();
    for folder in &folders {
        if folder.starts_with("/Applications") {
            if writable(folder) {
                return Ok(folder.join(app_name));
            }
        } else if std::fs::create_dir_all(folder).is_ok() && writable(folder) {
            return Ok(folder.join(app_name));
        }
    }
    Err("Neither Applications folder can be written to, so nothing was installed.".into())
}

/// Whether the person can put something in this folder (tried, not guessed).
fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".hub-write-test-{}", std::process::id()));
    let ok = std::fs::create_dir(&probe).is_ok();
    let _ = std::fs::remove_dir(&probe);
    ok
}

/// A hidden name beside `target` for the hub's own use while it replaces an app.
fn beside(target: &Path, kind: &str) -> Option<PathBuf> {
    let name = target.file_name()?.to_string_lossy().to_string();
    Some(target.with_file_name(format!(".{name}.hub-{kind}-{}", std::process::id())))
}

/// Step 5: copies `source` beside `target`, checks the copy, and puts it in place in one step. An app already there is moved aside first and
/// deleted once the new one is in; if the new one cannot be put in, the old one goes back.
fn put_in_place(source: &Path, target: &Path, bundle_id: &str, what: &str) -> Result<(), String> {
    let new = beside(target, "new").ok_or("The app's place could not be worked out.")?;
    let old = beside(target, "old").ok_or("The app's place could not be worked out.")?;
    let _ = std::fs::remove_dir_all(&new);
    let copied = Command::new("/usr/bin/ditto").arg(source).arg(&new).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let result = (|| {
        if !copied {
            return Err(format!("The {what} could not be copied to {}. Nothing was changed.", target.parent().unwrap_or(target).display()));
        }
        check_app(&new, bundle_id, what)?;
        let there = std::fs::symlink_metadata(target).is_ok();
        if there {
            std::fs::rename(target, &old).map_err(|_| format!("The {what} already there could not be replaced. Nothing was changed."))?;
        }
        if std::fs::rename(&new, target).is_err() {
            if there {
                let _ = std::fs::rename(&old, target);
            }
            return Err(format!("The {what} could not be put in place. Nothing was changed."));
        }
        if there {
            let _ = std::fs::remove_dir_all(&old);
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&new);
    result
}

/// The whole install or update of an app (the catalog's installed_as is the app's name in Applications, and its program_file is the bundle
/// identifier, on a Mac).
pub fn install(hub: &Hub, app: &App, release: &Release, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let image = fetch_image(&app.id, release, cancel, report)?;
    let result = (|| {
        let mounted = Mounted::attach(&image)?;
        let source = mounted.app(&app.installed_as)?;
        check_app(&source, &app.program_file, "app").map_err(|why| format!("{why} Nothing was installed."))?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled. Nothing was installed.".to_string());
        }
        let Some(_turn) = closed_and_my_turn(hub, app, cancel, report) else {
            return Err("Cancelled. Nothing was installed.".to_string());
        };
        report(event(&app.id, "installing", "Installing"));
        // Looked at now, not before the wait: the app may have been moved or removed meanwhile.
        let target = match system::find_app(&[], &app.installed_as, &app.program_file).and_then(|e| e.folder()) {
            Some(place) => place,
            None => new_place(&app.installed_as)?,
        };
        put_in_place(&source, &target, &app.program_file, "app")?;
        drop(mounted);
        match macsys::bundle_facts(&target) {
            Some((id, version)) if id.eq_ignore_ascii_case(&app.program_file) && macsys::three_numbers(&version) == release.windows_version.trim() => {
                let mut saved = hub.saved.lock().unwrap();
                saved.installed.insert(app.id.clone(), Record { version: release.version.clone(), windows_version: release.windows_version.clone() });
                let _ = saved.save();
                Ok(())
            }
            Some((_, version)) => Err(format!("{} was copied, but it says it is version {version}, not {}.", app.name, release.windows_version)),
            None => Err(format!("{} was copied, but it could not be read back.", app.name)),
        }
    })();
    let _ = std::fs::remove_file(&image);
    result
}

/// Moves the app to the Trash (it can be put back from there), once it is closed.
pub fn uninstall(hub: &Hub, app: &App, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let place = system::find_app(&[], &app.installed_as, &app.program_file)
        .and_then(|e| e.folder())
        .ok_or(format!("{} is not in Applications.", app.name))?;
    let Some(_turn) = closed_and_my_turn(hub, app, cancel, report) else {
        return Err("Cancelled. Nothing was removed.".into());
    };
    report(event(&app.id, "removing", "Removing"));
    trash(&place).map_err(|_| format!("The Mac did not let the hub move {} to the Trash. You can drag it there from Applications yourself.", app.name))?;
    if std::fs::symlink_metadata(&place).is_ok() {
        return Err(format!("{} is still in Applications.", app.name));
    }
    let mut saved = hub.saved.lock().unwrap();
    saved.installed.remove(&app.id);
    let _ = saved.save();
    Ok(())
}

/// Moves a file or folder to the person's Trash, as the Finder does.
fn trash(path: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    objc2::rc::autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).map_err(|e| e.localizedDescription().to_string())
    })
}

/// The app the hub is running from: <name>.app, three folders up from its program file.
fn this_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?.parent()?.parent()?.to_path_buf();
    (app.extension().is_some_and(|e| e == "app") && exe.parent()?.ends_with("Contents/MacOS")).then_some(app)
}

/// The hub's own update: the same checks on the hub's own image, then the new hub takes this one's place. A small helper waits for this hub to
/// close, opens the new one and deletes the old one. Nothing is asked of the person, and no administrator is needed (the hub replaces itself
/// where it is, which the person put it in).
pub fn update_hub(release: &Release, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let b = brand();
    let here = this_app().ok_or("The hub could not find its own app, so it was not updated.")?;
    let image = fetch_image("hub", release, cancel, report)?;
    let result = (|| {
        let mounted = Mounted::attach(&image)?;
        let source = mounted.app(&format!("{}.app", b.product_name))?;
        check_app(&source, &b.identifier, "new hub").map_err(|why| format!("{why} The hub was not updated."))?;
        report(event("hub", "installing", "Installing"));
        // The new hub is copied and checked beside this one, then this one is moved aside and the new one put in its place.
        let new = beside(&here, "new").ok_or("The hub's place could not be worked out.")?;
        let old = beside(&here, "old").ok_or("The hub's place could not be worked out.")?;
        let _ = std::fs::remove_dir_all(&new);
        let copied = Command::new("/usr/bin/ditto").arg(&source).arg(&new).status().is_ok_and(|s| s.success());
        drop(mounted);
        if !copied {
            let _ = std::fs::remove_dir_all(&new);
            return Err(format!("The new hub could not be copied beside this one. Move {} to Applications, then update again.", b.product_name));
        }
        if let Err(why) = check_app(&new, &b.identifier, "new hub") {
            let _ = std::fs::remove_dir_all(&new);
            return Err(why);
        }
        if std::fs::rename(&here, &old).is_err() {
            let _ = std::fs::remove_dir_all(&new);
            return Err(format!("The hub could not replace itself where it is. Move {} to Applications, then update again.", b.product_name));
        }
        if std::fs::rename(&new, &here).is_err() {
            let _ = std::fs::rename(&old, &here);
            let _ = std::fs::remove_dir_all(&new);
            return Err("The new hub could not be put in place. The hub was not updated.".into());
        }
        // Waits for this hub to end, opens the new one, and deletes the old one. The paths are passed as values, never as part of the script.
        Command::new("/bin/sh")
            .args(["-c", r#"while /bin/kill -0 "$1" 2>/dev/null; do /bin/sleep 0.3; done; /usr/bin/open "$2"; /bin/rm -rf "$3""#, "hub-update"])
            .arg(std::process::id().to_string())
            .arg(&here)
            .arg(&old)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|_| "The new hub is in place, but it could not be opened. Open it from Applications.".to_string())
    })();
    let _ = std::fs::remove_file(&image);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_requirement_names_the_app_and_the_brands_team() {
        let r = requirement("org.openstage.assess", "5TXPT7BQN2");
        assert!(r.starts_with("anchor apple generic and identifier \"org.openstage.assess\""));
        assert!(r.ends_with("certificate leaf[subject.OU] = \"5TXPT7BQN2\""));
        assert!(r.contains("1.2.840.113635.100.6.1.13"), "a Developer ID application certificate");
    }

    /// A program the Mac itself ships is signed by Apple, not by the brand's team: refused.
    #[test]
    fn an_app_of_another_developer_is_refused() {
        let why = check_app(Path::new("/System/Applications/Calculator.app"), "com.apple.calculator", "app").unwrap_err();
        assert!(why.contains("not signed by the expected developer"), "{why}");
        assert!(check_app(Path::new("/nowhere/Nothing.app"), "org.example.nothing", "app").is_err());
    }

    #[test]
    fn a_new_app_is_copied_in_and_an_old_one_is_replaced_only_when_the_copy_passes() {
        let dir = std::env::temp_dir().join(format!("hub-place {}", std::process::id()));
        let target = dir.join("Thing.app");
        std::fs::create_dir_all(target.join("Contents")).unwrap();
        std::fs::write(target.join("Contents").join("old"), b"old").unwrap();
        let source = dir.join("source").join("Thing.app");
        std::fs::create_dir_all(source.join("Contents")).unwrap();
        // An unsigned app fails the check of the copy: the app already there is left as it was, and nothing is left beside it.
        assert!(put_in_place(&source, &target, "org.example.thing", "app").is_err());
        assert!(target.join("Contents").join("old").is_file());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Opens a real image and checks the real app in it: cargo test -- --ignored. Set SUITE_DMG and SUITE_DMG_APP (and SUITE_DMG_ID).
    #[test]
    #[ignore = "needs a suite app's disk image"]
    fn a_suite_apps_image_opens_and_its_app_passes() {
        let image = PathBuf::from(std::env::var("SUITE_DMG").unwrap());
        let mounted = Mounted::attach(&image).unwrap();
        let app = mounted.app(&std::env::var("SUITE_DMG_APP").unwrap()).unwrap();
        assert_eq!(check_app(&app, &std::env::var("SUITE_DMG_ID").unwrap(), "app"), Ok(()));
        let at = mounted.at.clone();
        drop(mounted);
        assert!(!at.exists(), "closed and its folder gone");
    }
}
