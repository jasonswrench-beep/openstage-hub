// SPDX-License-Identifier: Apache-2.0
//! Install and update use the same six steps (the spec's "Installing, updating and opening"):
//! 1. download the installer named in the catalog into the hub's own download folder (GitHub addresses only);
//! 2. check its SHA-256 against the catalog; a mismatch deletes the file and stops. From here until step 5 has started it, the file is held
//!    open, so nothing can change or replace it after the check;
//! 3. check its code signature with Windows' own check: valid, timestamped, and the brand's own certificate; anything else deletes it and stops;
//! 4. if the app is running, ask the person to close it and wait (the hub never closes an app itself: that could lose unsaved work). For an
//!    add-on, the apps that use it are the ones that must be closed;
//! 5. run the installer with its quiet switch (it shows its own progress bar, not its pages; installs are per user, so no administrator). Over
//!    an app that is already installed it is told that it is an update, so that the app's settings, shortcuts and start-up entry are kept;
//! 6. read the installed version back from Windows' installed apps list (an add-on's from its version.json) and confirm it, then delete the
//!    download.
//!
//! On a Mac, install, remove and the hub's own update are in mac/jobs.rs; the waiting and the one-installer-at-a-time turn are shared.
#![cfg_attr(target_os = "macos", allow(dead_code))]

use crate::catalog::{App, Release};
use crate::hub::{self, Hub};
#[cfg_attr(target_os = "macos", allow(unused_imports))]
use crate::state::{self, Record};
use crate::system;
use crate::trust;
use serde::Serialize;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobEvent {
    /// The app's id, or "hub" for the hub's own update.
    pub id: String,
    /// downloading, checking, waiting, installing, removing, done, failed or cancelled.
    pub stage: String,
    pub received: u64,
    pub total: u64,
    /// One plain sentence: what is happening, or what failed.
    pub message: String,
}

pub type Report<'a> = &'a dyn Fn(JobEvent);

#[cfg(target_os = "macos")]
#[path = "mac/jobs.rs"]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::{install, uninstall, update_hub};

fn event(id: &str, stage: &str, message: impl Into<String>) -> JobEvent {
    JobEvent { id: id.into(), stage: stage.into(), received: 0, total: 0, message: message.into() }
}

/// A file name for the download that cannot step out of the download folder.
fn download_path(id: &str, version: &str, ext: &str) -> PathBuf {
    let clean = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect::<String>();
    state::downloads_dir().join(format!("{}-{}-setup.{ext}", clean(id), clean(version)))
}

/// An installer that passed its checks, held open so it stays the file that was checked.
pub struct Checked {
    pub path: PathBuf,
    held: File,
}

/// Steps 1 to 3: the installer downloaded and checked, or why not. A file that fails a check is deleted.
pub fn fetch_and_check(id: &str, release: &Release, cancel: &AtomicBool, report: Report) -> Result<Checked, String> {
    std::fs::create_dir_all(state::downloads_dir()).map_err(|_| "The hub's download folder could not be made.".to_string())?;
    let file = download_path(id, &release.version, "exe");
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut progress = |received: u64, _total: u64| {
        if last.elapsed() >= Duration::from_millis(200) || received == release.size {
            last = Instant::now();
            report(JobEvent { id: id.into(), stage: "downloading".into(), received, total: release.size, message: "Downloading".into() });
        }
    };
    report(JobEvent { id: id.into(), stage: "downloading".into(), received: 0, total: release.size, message: "Downloading".into() });
    crate::net::download(&release.url, &file, release.size, cancel, &mut progress).map_err(|e| e.words("installer"))?;

    report(event(id, "checking", "Checking"));
    match check_held(&file, &release.sha256, cancel) {
        Ok(held) => Ok(Checked { path: file, held }),
        Err(why) => {
            let _ = std::fs::remove_file(&file);
            Err(why)
        }
    }
}

/// Steps 2 and 3 on a downloaded file, which is held open from before its checksum is computed.
fn check_held(file: &Path, sha256: &str, cancel: &AtomicBool) -> Result<File, String> {
    let unreadable = |_| "The download could not be read back to check it, so nothing was installed.".to_string();
    let mut held = trust::hold(file).map_err(unreadable)?;
    if !trust::sha256_of(&mut held).map_err(unreadable)?.eq_ignore_ascii_case(sha256) {
        return Err("The download did not match its checksum, so nothing was installed.".into());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled. Nothing was installed.".into());
    }
    trust::check_installer(file).map_err(|why| format!("{why} Nothing was installed."))?;
    Ok(held)
}

/// Step 4: waits while the app (or, for an add-on, any app that uses it) is open. Returns false when the person cancelled.
fn wait_until_closed(app: &App, installed: &[system::Installed], cancel: &AtomicBool, report: Report) -> bool {
    let mut said: Option<String> = None;
    while let Some(open) = hub::open_now(app, installed) {
        if said.as_deref() != Some(open.as_str()) {
            report(event(&app.id, "waiting", format!("Close {open} to continue. The hub waits; it never closes an app itself.")));
            said = Some(open);
        }
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(800));
    }
    true
}

/// Waits until no other installer or uninstaller is running, and takes the turn. Nothing when the person cancelled first. `waiting` is called
/// once, if there is a wait.
fn wait_turn<'a>(installer: &'a Mutex<()>, cancel: &AtomicBool, waiting: &dyn Fn()) -> Option<MutexGuard<'a, ()>> {
    let mut said = false;
    loop {
        match installer.try_lock() {
            Ok(turn) => return Some(turn),
            Err(TryLockError::Poisoned(turn)) => return Some(turn.into_inner()),
            Err(TryLockError::WouldBlock) => {}
        }
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        if !said {
            waiting();
            said = true;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// Waits until the app is closed and it is this job's turn. The turn is never held while waiting for the person to close an app.
fn closed_and_my_turn<'a>(hub: &'a Hub, app: &App, cancel: &AtomicBool, report: Report) -> Option<MutexGuard<'a, ()>> {
    // Where the apps are installed is looked at once; whether they are open, each time.
    let installed = system::installed_apps();
    loop {
        if !wait_until_closed(app, &installed, cancel, report) {
            return None;
        }
        let turn = wait_turn(&hub.installer, cancel, &|| report(event(&app.id, "waiting", "Waiting for another installer to finish.")))?;
        if hub::open_now(app, &installed).is_none() {
            return Some(turn);
        }
    }
}

/// Starts a held program, then lets it go: once it has started, Windows itself keeps the running file from being changed.
fn start_held(program: &Path, args: &[String], held: File) -> Result<std::process::Child, String> {
    let mut command = std::process::Command::new(program);
    for arg in args {
        // NSIS reads /D= only as the last word of its command line, written without quotes even when the folder has spaces.
        #[cfg(windows)]
        if arg.starts_with("/D=") {
            use std::os::windows::process::CommandExt;
            command.raw_arg(arg);
            continue;
        }
        command.arg(arg);
    }
    if let Some(folder) = program.parent() {
        command.current_dir(folder);
    }
    let started = command.spawn();
    drop(held);
    match started {
        Ok(child) => Ok(child),
        // ERROR_ELEVATION_REQUIRED
        Err(e) if e.raw_os_error() == Some(740) => {
            Err(format!("The installer asked for administrator rights. {} apps install for one person and never need them, so it was not run.", crate::brand::brand().short_name))
        }
        Err(_) => Err("Windows could not start the installer.".into()),
    }
}

/// Runs a held program and waits for it. Its exit code, or why it could not start.
fn run_and_wait(program: &Path, args: &[String], held: File) -> Result<i32, String> {
    let mut child = start_held(program, args, held)?;
    Ok(child.wait().ok().and_then(|s| s.code()).unwrap_or(-1))
}

/// The switches an app's installer is run with: the catalog's, and over an app Windows lists as installed also /UPDATE for the installers that
/// take /P (Tauri's, which the apps' own Check for updates runs the same way). Without it, such an installer that finds the same version number in
/// Windows (a Reinstall, or alpha 4 to alpha 5, both 0.1.0 there) runs the old uninstaller first, as if the person were removing the app: its
/// shortcuts and start-up entry go, and an app that clears its settings when it is uninstalled clears them. A first install is not told so,
/// because an update makes no shortcuts. Nor is an app found only in its folder, which Windows does not list: its installer finds no uninstaller
/// to run, and as an update it would leave the app without shortcuts (Prism Codebook 0.1.1, 2026-12-12). Other installers (/S, /SILENT) look
/// after this themselves.
fn install_switches(quiet_switch: &[String], listed: bool) -> Vec<String> {
    let has = |s: &str| quiet_switch.iter().any(|q| q.eq_ignore_ascii_case(s));
    let mut switches = quiet_switch.to_vec();
    if listed && has("/P") && !has("/UPDATE") {
        switches.push("/UPDATE".into());
    }
    switches
}

/// The whole install or update of an app.
#[cfg(not(target_os = "macos"))]
pub fn install(hub: &Hub, app: &App, release: &Release, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let Checked { path: file, held } = fetch_and_check(&app.id, release, cancel, report)?;
    let result = (|| {
        let Some(_turn) = closed_and_my_turn(hub, app, cancel, report) else {
            return Err("Cancelled. Nothing was installed.".to_string());
        };
        report(event(&app.id, "installing", "Installing"));
        // Looked at now, not before the wait: the app may have been removed meanwhile.
        let mut switches = install_switches(&app.quiet_switch, is_listed(app));
        switches.extend(unlisted_folder_switch(app, &app.quiet_switch));
        let code = run_and_wait(&file, &switches, held)?;
        if code != 0 {
            return Err(format!("The installer stopped with an error (code {code}), so {} may not have been installed.", app.name));
        }
        if app.add_on.is_some() {
            // An add-on's version file has its whole version, so it needs no record of its own.
            return match hub::add_on_version(app) {
                Some(v) if v == release.version.trim() => Ok(()),
                Some(v) => Err(format!("The installer finished, but {}'s version file says {v}, not {}.", app.name, release.version)),
                None => Err(format!("The installer finished, but {}'s version file is not in its folder.", app.name)),
            };
        }
        let after = system::installed_apps();
        let listed = system::find_installed(&after, &app.installed_as).map(|e| e.display_version.trim().to_string());
        match listed {
            Some(v) if v == release.windows_version.trim() => {
                let mut saved = hub.saved.lock().unwrap();
                saved.installed.insert(app.id.clone(), Record { version: release.version.clone(), windows_version: v });
                let _ = saved.save();
                Ok(())
            }
            Some(v) => Err(format!("The installer finished, but Windows lists {} as version {v}, not {}.", app.name, release.windows_version)),
            None => Err(format!("The installer finished, but Windows does not list {} as installed.", app.name)),
        }
    })();
    let _ = std::fs::remove_file(&file);
    result
}

/// For an app found in its usual folder but not listed by Windows, the switch that tells its installer to install into that folder (/D=, for
/// the installers that take /P). Without it, such an installer goes back to the folder it last recorded, which for these apps is the trial
/// copy's folder that was removed, and the person would end up with two copies. Nothing for an app Windows lists, or for other installers.
fn unlisted_folder_switch(app: &App, quiet_switch: &[String]) -> Option<String> {
    if app.add_on.is_some() || !quiet_switch.iter().any(|q| q.eq_ignore_ascii_case("/P")) {
        return None;
    }
    let list = system::installed_apps();
    if system::find_installed(&list, &app.installed_as).is_some() {
        return None;
    }
    let folder = system::find_app(&list, &app.installed_as, &app.program_file)?.folder()?;
    dir_switch(&folder)
}

/// `/D=<folder>` for a folder NSIS can take: a full path with no quote in it.
fn dir_switch(folder: &Path) -> Option<String> {
    let text = folder.to_str()?;
    (folder.is_absolute() && !text.contains('"')).then(|| format!("/D={}", text.trim_end_matches('\\')))
}

/// Whether Windows lists an app as installed now (an add-on is never listed). An app found only in its usual folder is not.
fn is_listed(app: &App) -> bool {
    app.add_on.is_none() && system::find_installed(&system::installed_apps(), &app.installed_as).is_some()
}


/// Other downloads (a portable copy or an add-on): downloaded, its SHA-256 checked, and put in the person's Downloads folder, shown in File
/// Explorer. Nothing is run.
pub fn download_extra(app: &App, index: usize, cancel: &AtomicBool, report: Report) -> Result<PathBuf, String> {
    let extra = app.extras.get(index).ok_or("That download is not in the catalog.")?;
    std::fs::create_dir_all(state::downloads_dir()).map_err(|_| "The hub's download folder could not be made.".to_string())?;
    let file = download_path(&app.id, &format!("extra-{index}"), "part");
    report(JobEvent { id: app.id.clone(), stage: "downloading".into(), received: 0, total: extra.size, message: "Downloading".into() });
    let mut progress = |received: u64, _| {
        report(JobEvent { id: app.id.clone(), stage: "downloading".into(), received, total: extra.size, message: "Downloading".into() })
    };
    crate::net::download(&extra.url, &file, extra.size, cancel, &mut progress).map_err(|e| e.words("download"))?;
    report(event(&app.id, "checking", "Checking"));
    if !trust::sha256_file(&file).is_ok_and(|s| s.eq_ignore_ascii_case(&extra.sha256)) {
        let _ = std::fs::remove_file(&file);
        return Err("The download did not match its checksum, so it was deleted.".into());
    }
    let downloads = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads")).ok_or("Your Downloads folder could not be found.")?;
    let mut target = downloads.join(&extra.file_name);
    let mut n = 1;
    while target.exists() {
        let stem = Path::new(&extra.file_name).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let ext = Path::new(&extra.file_name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        target = downloads.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    if std::fs::rename(&file, &target).is_err() {
        std::fs::copy(&file, &target).map_err(|_| "The download could not be put in your Downloads folder.".to_string())?;
        let _ = std::fs::remove_file(&file);
    }
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", target.display())).spawn();
    Ok(target)
}

/// Runs the app's own uninstaller (the one Windows lists) without its questions, and waits until Windows no longer lists the app.
#[cfg(not(target_os = "macos"))]
pub fn uninstall(hub: &Hub, app: &App, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let list = system::installed_apps();
    // An add-on is only ever what Windows lists; an app may also be found in its usual folder, with its own uninstaller beside it.
    let found = match app.add_on {
        None => system::find_app(&list, &app.installed_as, &app.program_file),
        Some(_) => system::find_installed(&list, &app.installed_as).cloned(),
    };
    let entry = &found.ok_or(format!("Windows does not list {} as installed.", app.name))?;
    // An add-on's uninstaller runs from its folder under %ProgramData%, where other accounts can add files unless the add-on's installer locked
    // it. A file put beside the signed uninstaller could run with it, and the signature check would not see it. The folder Windows lists, which
    // the uninstaller is taken from, must also be that same folder, so the check is of the place the uninstaller actually runs from.
    if app.add_on.is_some() {
        let own = hub::install_folder(app, &list);
        if !own.as_deref().is_some_and(|own| same_folder(entry.folder().as_deref(), own)) {
            return Err(format!(
                "Windows lists {} as installed somewhere other than its own folder, so its uninstaller was not run, and nothing was removed. You can remove it in Windows' Settings.",
                app.name
            ));
        }
        if !own.is_some_and(|f| system::kept_to_me_or_system(&f)) {
            return Err(format!(
                "{}'s folder can be changed by other accounts on this computer, so its uninstaller was not run, and nothing was removed. Whoever looks after this computer can remove it in Windows' Settings.",
                app.name
            ));
        }
    }
    let Some(_turn) = closed_and_my_turn(hub, app, cancel, report) else {
        return Err("Cancelled. Nothing was removed.".into());
    };
    let (program, held) = match listed_uninstaller(entry).and_then(|p| trusted_uninstaller(&p).map(|held| (p, held))) {
        Ok(found) => found,
        Err(why) => {
            // Windows' own list can be changed by any program the person runs, so a program it names is not simply run. The person can still
            // remove the app from its folder or from Windows' Settings.
            let opened = entry.folder().filter(|f| f.is_dir()).is_some_and(|f| system::shell_open(&f.to_string_lossy()).is_ok());
            let next = if opened { " Its folder has been opened." } else { "" };
            return Err(format!("{why} It was not run, and nothing was removed. You can remove {} in Windows' Settings.{next}", app.name));
        }
    };
    report(event(&app.id, "removing", "Removing"));
    // The switches are the signed catalog's, never the list's.
    let code = run_and_wait(&program, &app.quiet_uninstall_switch, held)?;
    if code != 0 {
        return Err(format!("The uninstaller stopped with an error (code {code})."));
    }
    // Most uninstallers copy themselves elsewhere and carry on after the first one ends, so the hub watches Windows' list for up to two minutes.
    let until = Instant::now() + Duration::from_secs(120);
    while Instant::now() < until {
        let gone = match app.add_on {
            None => system::find_app(&system::installed_apps(), &app.installed_as, &app.program_file).is_none(),
            Some(_) => system::find_installed(&system::installed_apps(), &app.installed_as).is_none(),
        };
        if gone {
            let mut saved = hub.saved.lock().unwrap();
            saved.installed.remove(&app.id);
            let _ = saved.save();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    Err(format!("The uninstaller finished, but Windows still lists {}.", app.name))
}

/// The uninstaller Windows lists for an app: a program named like an uninstaller (uninstall.exe, unins000.exe), directly in the app's own
/// install folder. Only which program it is comes from the list; what follows it there is not used.
fn listed_uninstaller(entry: &system::Installed) -> Result<PathBuf, String> {
    let listed = [&entry.quiet_uninstall_string, &entry.uninstall_string].into_iter().find(|s| !s.trim().is_empty()).ok_or("Windows lists no uninstaller.")?;
    let (program, _) = system::split_command(listed).ok_or("The uninstaller Windows lists could not be read.")?;
    if !program.is_file() {
        return Err("The uninstaller Windows lists is not there any more.".into());
    }
    let place = |p: Option<&Path>| p.and_then(|p| std::fs::canonicalize(p).ok());
    let folder = place(entry.folder().as_deref());
    let named = program.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("unins"));
    if !named || folder.is_none() || place(program.parent()) != folder {
        return Err("The uninstaller Windows lists is not the one in the app's own folder.".into());
    }
    Ok(program)
}

/// Whether the folder Windows lists is the given folder, once both are resolved the way `listed_uninstaller` resolves them (a folder that is
/// not there is never the same).
fn same_folder(listed: Option<&Path>, own: &Path) -> bool {
    let place = |p: &Path| std::fs::canonicalize(p).ok();
    listed.and_then(place).is_some_and(|l| place(own).is_some_and(|o| o == l))
}

/// An app's uninstaller, held open once its signature has been checked, or why it is not trusted.
fn trusted_uninstaller(program: &Path) -> Result<File, String> {
    let held = trust::hold(program).map_err(|_| "The uninstaller Windows lists could not be read to check it.".to_string())?;
    trust::check_uninstaller(program)?;
    Ok(held)
}

/// The hub's own update: the same checks on its own installer, which is started directly (no command line is built from its path) and then runs
/// while this hub closes. /P shows its progress bar only, /R starts the new hub when it is done, and /UPDATE keeps the installer from running the
/// old hub's uninstaller first (it would when both have the same number), which clears the hub's settings and its Start with Windows entry.
#[cfg(not(target_os = "macos"))]
pub fn update_hub(release: &Release, cancel: &AtomicBool, report: Report) -> Result<(), String> {
    let Checked { path, held } = fetch_and_check("hub", release, cancel, report)?;
    report(event("hub", "installing", "Installing"));
    start_held(&path, &hub_setup_switches(), held).map(|_| ()).map_err(|_| "Windows could not start the hub's installer.".to_string())
}

fn hub_setup_switches() -> [String; 3] {
    ["/P".into(), "/R".into(), "/UPDATE".into()]
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("{name} {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_changed_after_the_download_is_refused_and_one_that_is_checked_is_held() {
        let dir = folder("hub-check");
        let file = dir.join("setup.exe");
        std::fs::write(&file, b"MZ not a real setup").unwrap();
        let sum = trust::sha256_file(&file).unwrap();
        let cancel = AtomicBool::new(false);
        // Changed between the download and the check.
        std::fs::write(&file, b"MZ something else").unwrap();
        assert!(check_held(&file, &sum, &cancel).unwrap_err().contains("did not match its checksum"));
        // The right bytes, but not signed: refused all the same, and let go of.
        std::fs::write(&file, b"MZ not a real setup").unwrap();
        assert!(check_held(&file, &sum, &cancel).is_err());
        std::fs::remove_file(&file).expect("a refused file is let go, so it can be deleted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_installed_app_is_updated_and_a_new_one_is_installed() {
        let s = |list: &[&str]| list.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(install_switches(&s(&["/P"]), true), ["/P", "/UPDATE"], "its settings, shortcuts and start-up entry are kept");
        assert_eq!(install_switches(&s(&["/P"]), false), ["/P"], "a first install, or an app Windows does not list, gets its shortcuts");
        assert_eq!(install_switches(&s(&["/P", "/UPDATE"]), true), ["/P", "/UPDATE"], "once");
        // The other installers are left as the catalog has them.
        for other in [s(&["/S"]), s(&["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER"])] {
            assert_eq!(install_switches(&other, true), other);
            assert_eq!(install_switches(&other, false), other);
        }
    }

    #[test]
    fn an_unlisted_app_is_installed_back_into_its_own_folder() {
        let folder = PathBuf::from(r"C:\Users\A\AppData\Local\Prism Reference Manager");
        assert_eq!(dir_switch(&folder).as_deref(), Some(r"/D=C:\Users\A\AppData\Local\Prism Reference Manager"));
        assert_eq!(dir_switch(&PathBuf::from(r"C:\Users\A\AppData\Local\PrismQDA\")).as_deref(), Some(r"/D=C:\Users\A\AppData\Local\PrismQDA"));
        assert_eq!(dir_switch(&PathBuf::from(r"PrismQDA")), None, "a full path only");
        assert_eq!(dir_switch(&PathBuf::from(r#"C:\A" /S"#)), None, "nothing that could end the switch");
    }

    #[test]
    fn only_an_uninstaller_in_the_apps_own_folder_is_taken_from_the_list() {
        let dir = folder("hub-listed");
        let app = dir.join("App x");
        std::fs::create_dir_all(app.join("inner")).unwrap();
        for f in ["App x/uninstall.exe", "App x/unins000.exe", "App x/app-x.exe", "App x/inner/uninstall.exe", "uninstall.exe"] {
            std::fs::write(dir.join(f), b"MZ").unwrap();
        }
        let entry = |quiet: String, plain: String, at: Option<PathBuf>| system::Installed { install_location: at, uninstall_string: plain, quiet_uninstall_string: quiet, ..Default::default() };
        let quoted = |p: PathBuf| format!("\"{}\"", p.display());
        let home = || Some(app.clone());
        // As the suite's installers write them: the NSIS ones, and Inno's with its own quiet string and a folder that ends in a backslash.
        assert_eq!(listed_uninstaller(&entry(String::new(), quoted(app.join("uninstall.exe")), home())), Ok(app.join("uninstall.exe")));
        let inno = entry(format!("{} /SILENT", quoted(app.join("unins000.exe"))), quoted(app.join("unins000.exe")), Some(PathBuf::from(format!("{}\\", app.display()))));
        assert_eq!(listed_uninstaller(&inno), Ok(app.join("unins000.exe")));
        // A genuine program of the suite, but not this app's uninstaller; another folder's; one reached through the folder; and none.
        for other in [app.join("app-x.exe"), dir.join("uninstall.exe"), app.join("inner").join("uninstall.exe"), app.join("..").join("uninstall.exe"), app.join("gone.exe")] {
            assert!(listed_uninstaller(&entry(String::new(), quoted(other.clone()), home())).is_err(), "{}", other.display());
        }
        assert!(listed_uninstaller(&entry(String::new(), String::new(), home())).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_add_ons_uninstaller_is_run_only_from_its_own_folder() {
        let dir = folder("hub-same-folder");
        let own = dir.join("GPU Voice Pack");
        let elsewhere = dir.join("Elsewhere");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert!(same_folder(Some(&own), &own));
        // Written another way (a trailing backslash, a step out and back in): still the same place.
        assert!(same_folder(Some(&PathBuf::from(format!("{}\\", own.display()))), &own));
        assert!(same_folder(Some(&own.join("..").join("GPU Voice Pack")), &own));
        // A listed location elsewhere, none at all, or one that is not there: not the add-on's own folder.
        assert!(!same_folder(Some(&elsewhere), &own));
        assert!(!same_folder(None, &own));
        assert!(!same_folder(Some(&dir.join("gone")), &dir.join("gone")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reads this computer's installed apps (it runs nothing): cargo test -- --ignored --nocapture
    #[test]
    #[ignore = "reads this computer's installed apps"]
    fn every_installed_suite_apps_own_uninstaller_is_accepted() {
        let mut found = 0;
        for entry in system::installed_apps() {
            let Some((program, _)) = system::split_command(&entry.uninstall_string) else { continue };
            if !program.is_file() || trust::check_uninstaller(&program).is_err() {
                continue;
            }
            found += 1;
            let taken = listed_uninstaller(&entry);
            println!("{} {:?}", entry.display_name, taken.is_ok());
            assert!(taken.is_ok_and(|p| trusted_uninstaller(&p).is_ok()), "{}", entry.display_name);
        }
        assert!(found > 0, "no app of the brand's signer is installed here");
    }

    #[test]
    fn one_installer_runs_at_a_time_and_a_waiting_one_can_be_cancelled() {
        let installer = Mutex::new(());
        let running = std::sync::atomic::AtomicUsize::new(0);
        let most = std::sync::atomic::AtomicUsize::new(0);
        let waited = std::sync::atomic::AtomicUsize::new(0);
        let never = AtomicBool::new(false);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    let turn = wait_turn(&installer, &never, &|| { waited.fetch_add(1, Ordering::SeqCst); });
                    assert!(turn.is_some());
                    most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(120));
                    running.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        assert_eq!(most.load(Ordering::SeqCst), 1);
        assert!(waited.load(Ordering::SeqCst) <= 3, "each says once that it waits");
        let _busy = installer.lock().unwrap();
        let cancelled = AtomicBool::new(true);
        assert!(wait_turn(&installer, &cancelled, &|| {}).is_none());
    }

    #[test]
    fn an_unsigned_stand_in_uninstaller_is_refused_and_let_go() {
        let dir = folder("hub-uninstaller");
        let file = dir.join("uninstall.exe");
        std::fs::write(&file, b"MZ not a real uninstaller").unwrap();
        let why = trusted_uninstaller(&file).unwrap_err();
        assert!(why.contains("uninstaller"), "{why}");
        std::fs::remove_file(&file).expect("a refused file is let go");
        assert!(trusted_uninstaller(&file).is_err(), "one that is not there");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The setup is started by its path, with no command line built from it, so a profile folder with % or & or spaces in its name is only a
    /// name. A copy of a Windows program stands in for the setup.
    #[test]
    fn a_held_program_starts_from_any_folder_name_and_is_then_let_go() {
        for name in ["hub 100%PATH% & co", "hub %TEMP%^^"] {
            let dir = folder(name);
            let program = dir.join("stand in.exe");
            std::fs::copy(r"C:\Windows\System32\whoami.exe", &program).unwrap();
            let held = trust::hold(&program).unwrap();
            assert!(std::fs::write(&program, b"swapped").is_err(), "held until it has started");
            let code = run_and_wait(&program, &["/upn".into()], held);
            assert!(code.is_ok(), "{name}: {code:?}");
            // Windows can refuse to delete a program for a moment after it has ended. A file still held would never be let go.
            let mut gone = std::fs::remove_dir_all(&dir);
            for _ in 0..50 {
                if gone.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
                gone = std::fs::remove_dir_all(&dir);
            }
            gone.expect("let go once it has ended");
        }
        assert_eq!(hub_setup_switches(), ["/P", "/R", "/UPDATE"], "quiet, start the hub again, and keep its settings");
    }
}
