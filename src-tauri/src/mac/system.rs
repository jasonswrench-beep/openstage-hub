// SPDX-License-Identifier: Apache-2.0
//! What the hub reads from and asks of a Mac:
//! - which of the suite's apps are installed: an app is its folder in Applications (the computer's, or the person's own ~/Applications), and
//!   its Info.plist says which app it is (its bundle identifier) and its version;
//! - which programs are running, so it never installs over an open app;
//! - Open at login: a launch agent of the person's own (~/Library/LaunchAgents), which needs no administrator;
//! - opening an app, a web page, or an app's place in the Finder.

use super::Installed;
use std::path::{Path, PathBuf};

/// The folders an app can be installed in, in the order they are looked at: the computer's Applications, then the person's own.
pub fn app_folders() -> Vec<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications")];
    if let Some(home) = crate::state::home() {
        folders.push(home.join("Applications"));
    }
    folders
}

/// What an app's Info.plist says: its bundle identifier and its short version.
pub fn bundle_facts(app: &Path) -> Option<(String, String)> {
    let info = plist::Value::from_file(app.join("Contents").join("Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let id = info.get("CFBundleIdentifier")?.as_string()?.trim().to_string();
    let version = info.get("CFBundleShortVersionString").and_then(|v| v.as_string()).unwrap_or_default().trim().to_string();
    Some((id, version))
}

/// An installed app: the folder `app_name` in one of the Applications folders that is an app (not a link to one) with the bundle identifier
/// `bundle_id`. Only plain names are looked up, never a path.
pub fn find_app(app_name: &str, bundle_id: &str) -> Option<Installed> {
    find_in(&app_folders(), app_name, bundle_id)
}

pub fn find_in(folders: &[PathBuf], app_name: &str, bundle_id: &str) -> Option<Installed> {
    let plain = !app_name.is_empty() && app_name.ends_with(".app") && !app_name.contains(['/', ':']) && !app_name.starts_with('.');
    if !plain || bundle_id.is_empty() {
        return None;
    }
    folders.iter().map(|f| f.join(app_name)).find_map(|app| {
        let is_folder = std::fs::symlink_metadata(&app).is_ok_and(|m| m.is_dir());
        let (id, version) = bundle_facts(&app).filter(|_| is_folder)?;
        id.eq_ignore_ascii_case(bundle_id).then(|| Installed {
            display_name: app_name.to_string(),
            display_version: three_numbers(&version),
            install_location: Some(app),
            uninstall_string: String::new(),
            quiet_uninstall_string: String::new(),
        })
    })
}

/// A version as the hub compares it: 1.0.2 from 1.0.2, from 1.0.2-beta.1 or from 1.0.2 (45).
pub fn three_numbers(version: &str) -> String {
    version.trim().split(['-', '+', ' ']).next().unwrap_or_default().to_string()
}

/// Whether a program inside this app (`<app>/Contents/...`) is running for this person.
pub fn is_running(app: &Path) -> bool {
    let inside = format!("{}/Contents/", app.to_string_lossy().trim_end_matches('/'));
    running_paths().iter().any(|p| p.starts_with(&inside))
}

/// The program file of every process this person can see.
fn running_paths() -> Vec<String> {
    let mut pids = vec![0i32; 4096];
    let bytes = (pids.len() * std::mem::size_of::<i32>()) as libc::c_int;
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut libc::c_void, bytes) };
    if count <= 0 {
        return vec![];
    }
    pids.truncate(count as usize);
    let mut paths = Vec::new();
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    for pid in pids.into_iter().filter(|p| *p > 0) {
        let n = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr() as *mut libc::c_void, buffer.len() as u32) };
        if n > 0 {
            paths.push(String::from_utf8_lossy(&buffer[..n as usize]).to_string());
        }
    }
    paths
}

/// The launch agent that opens the hub in the menu bar when the person logs in.
fn login_item() -> Option<PathBuf> {
    let b = crate::brand::brand();
    crate::state::home().map(|h| h.join("Library").join("LaunchAgents").join(format!("{}.plist", b.identifier)))
}

pub fn set_open_at_login(on: bool) -> Result<(), String> {
    let file = login_item().ok_or("Your home folder could not be found.")?;
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err("The hub could not be taken off the apps that open at login.".into()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|_| "The hub could not find its own program file.")?;
    let mut agent = plist::Dictionary::new();
    agent.insert("Label".into(), crate::brand::brand().identifier.clone().into());
    agent.insert("ProgramArguments".into(), plist::Value::Array(vec![exe.to_string_lossy().to_string().into(), "--tray".into()]));
    agent.insert("RunAtLoad".into(), true.into());
    agent.insert("ProcessType".into(), "Interactive".into());
    let mut bytes = Vec::new();
    plist::Value::Dictionary(agent).to_writer_xml(&mut bytes).map_err(|_| "The hub's login item could not be written.")?;
    crate::state::write_atomic(&file, &bytes).map_err(|_| "The hub could not be added to the apps that open at login.".to_string())
}

pub fn opens_at_login() -> bool {
    login_item().is_some_and(|f| f.is_file())
}

/// Opens a web page in the person's own browser, or an app, with the Mac's own `open`.
pub fn open(target: &str) -> Result<(), String> {
    std::process::Command::new("/usr/bin/open").arg(target).spawn().map(|_| ()).map_err(|_| "The Mac could not open it.".into())
}

/// Shows an app or a file in the Finder, selected.
pub fn reveal(path: &Path) -> Result<(), String> {
    std::process::Command::new("/usr/bin/open").arg("-R").arg(path).spawn().map(|_| ()).map_err(|_| "The Finder could not show it.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_app(folder: &Path, name: &str, id: &str, version: &str) -> PathBuf {
        let app = folder.join(name);
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIdentifier".into(), id.into());
        info.insert("CFBundleShortVersionString".into(), version.into());
        plist::Value::Dictionary(info).to_file_xml(app.join("Contents").join("Info.plist")).unwrap();
        app
    }

    #[test]
    fn an_app_is_found_by_its_name_and_its_bundle_identifier() {
        let base = std::env::temp_dir().join(format!("hub-mac-apps {}", std::process::id()));
        let (system, mine) = (base.join("Applications"), base.join("Home Applications"));
        let assess = fake_app(&mine, "OpenAssess.app", "org.openstage.assess", "1.0.2");
        fake_app(&system, "Other.app", "org.example.other", "2.0.0");
        let folders = [system.clone(), mine.clone()];
        let found = find_in(&folders, "OpenAssess.app", "org.openstage.assess").expect("in the person's own Applications");
        assert_eq!(found.display_version, "1.0.2");
        assert_eq!(found.folder(), Some(assess.clone()));
        // The computer's Applications comes first.
        let first = fake_app(&system, "OpenAssess.app", "org.openstage.assess", "1.0.3");
        assert_eq!(find_in(&folders, "OpenAssess.app", "org.openstage.assess").and_then(|f| f.folder()), Some(first));
        // Another app under that name, a name that is a path, and a link: not installed.
        assert!(find_in(&folders, "Other.app", "org.openstage.assess").is_none());
        for name in ["../Applications/OpenAssess.app", "OpenAssess", "", ".OpenAssess.app"] {
            assert!(find_in(&folders, name, "org.openstage.assess").is_none(), "{name}");
        }
        std::fs::remove_dir_all(system.join("OpenAssess.app")).unwrap();
        std::os::unix::fs::symlink(&assess, system.join("OpenAssess.app")).unwrap();
        assert_eq!(find_in(&folders[..1], "OpenAssess.app", "org.openstage.assess"), None, "a link is not an installed app");
        assert_eq!(three_numbers("1.0.2-beta.1"), "1.0.2");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn this_test_program_is_seen_running_and_a_made_up_app_is_not() {
        let me = std::env::current_exe().unwrap();
        let folder = me.parent().unwrap().parent().unwrap();
        // The test program is not in an app, so its folder stands in for one: <folder>/Contents/ is what is matched.
        let real = |p: &Path| std::fs::canonicalize(p).ok();
        assert!(running_paths().iter().any(|p| real(Path::new(p)) == real(&me)), "the list of running programs includes this one");
        assert!(!is_running(&folder.join("Not Running.app")));
    }
}
