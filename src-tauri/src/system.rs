// SPDX-License-Identifier: Apache-2.0
//! What the hub reads from and asks of Windows:
//! - the per-user installed apps list (HKCU\...\Uninstall), which is how it knows what is installed, including apps installed before the hub;
//! - the per-user start-up entry (HKCU\...\Run), for Start with Windows, which needs no administrator;
//! - which programs are running, so it never installs over an open app;
//! - which makers' graphics adapters the computer has, and an add-on's version file under %ProgramData%, for the add-ons;
//! - opening a program, a folder or a web page.
//!
//! On a Mac the same questions are answered by mac/system.rs: an app is its folder in Applications, Open at login stands for Start with
//! Windows, and there are no add-ons.

use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
#[path = "mac/system.rs"]
pub mod mac;

#[cfg_attr(not(windows), allow(dead_code))]
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
#[cfg_attr(not(windows), allow(dead_code))]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// One entry of Windows' per-user installed apps list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Installed {
    pub display_name: String,
    pub display_version: String,
    pub install_location: Option<PathBuf>,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
}

/// A registry path value may be written with quotes around it ("C:\...\OpenExplainer"); this is the folder without them.
pub fn unquote(text: &str) -> String {
    let t = text.trim();
    t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(t).to_string()
}

/// A command line from the installed apps list split into its program and the rest: "C:\x\uninstall.exe" /S gives (C:\x\uninstall.exe, [/S]).
pub fn split_command(command: &str) -> Option<(PathBuf, Vec<String>)> {
    let c = command.trim();
    let (program, rest) = if let Some(after) = c.strip_prefix('"') {
        let end = after.find('"')?;
        (&after[..end], &after[end + 1..])
    } else {
        // Unquoted: the program runs to the end of ".exe".
        let end = c.to_ascii_lowercase().find(".exe")? + 4;
        (&c[..end], &c[end..])
    };
    let args = rest.split_whitespace().map(str::to_string).collect();
    Some((PathBuf::from(program), args))
}

/// The installed copy of an app: the entry whose DisplayName is `name`. Its folder is InstallLocation, or else the folder of its uninstaller.
pub fn find_installed<'a>(list: &'a [Installed], name: &str) -> Option<&'a Installed> {
    list.iter().find(|i| i.display_name.trim().eq_ignore_ascii_case(name.trim()))
}

/// An installed app: the entry Windows lists by that name, or else the app's program in the folder its installer puts it in for one person
/// (`%LOCALAPPDATA%\<name>`, or `%LOCALAPPDATA%\Programs\<name>` for the installers that use that). The second covers an app whose entry in
/// Windows' list has gone while the app itself is still there (a trial copy installed and removed under the same name takes the entry with it),
/// which the hub would otherwise offer to install again.
#[cfg(not(target_os = "macos"))]
pub fn find_app(list: &[Installed], name: &str, program_file: &str) -> Option<Installed> {
    find_installed(list, name).cloned().or_else(|| local_app_data().and_then(|base| found_in(&base, name, program_file)))
}

/// On a Mac (where the catalog's names are the app's folder name and its bundle identifier): the app in one of the Applications folders.
#[cfg(target_os = "macos")]
pub fn find_app(_list: &[Installed], app_name: &str, bundle_id: &str) -> Option<Installed> {
    mac::find_app(app_name, bundle_id)
}

/// The app's program in one of its usual per-user folders under `base`, as an entry like the one Windows would list: its version from the
/// program file, and the uninstaller beside it. Only plain names are looked up, never a path.
pub fn found_in(base: &Path, name: &str, program_file: &str) -> Option<Installed> {
    let plain = |s: &str| !s.trim().is_empty() && s.trim() == s && !s.contains(['\\', '/', ':']) && s != "." && s != "..";
    if !plain(name) || !plain(program_file) {
        return None;
    }
    let folder = [base.join(name), base.join("Programs").join(name)].into_iter().find(|f| is_plain_file(&f.join(program_file)))?;
    let uninstaller = ["uninstall.exe", "unins000.exe"].iter().map(|u| folder.join(u)).find(|u| is_plain_file(u));
    Some(Installed {
        display_name: name.to_string(),
        display_version: file_version(&folder.join(program_file)).unwrap_or_default(),
        install_location: Some(folder),
        uninstall_string: uninstaller.map(|u| format!("\"{}\"", u.display())).unwrap_or_default(),
        quiet_uninstall_string: String::new(),
    })
}

fn is_plain_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

/// %LOCALAPPDATA%, where the suite's apps install for one person. From the environment, as the hub's own data folder is (state.rs), so a
/// trial run with another LOCALAPPDATA looks where its installers put the apps.
pub fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute())
}

/// A program's own version, as its file says (the first three numbers: 0.1.0 for 0.1.0.0), the way Windows' list gives an app's version.
#[cfg(windows)]
pub fn file_version(program: &Path) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
    let name = HSTRING::from(program.as_os_str());
    unsafe {
        let size = GetFileVersionInfoSizeW(&name, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&name, None, size, data.as_mut_ptr() as *mut _).ok()?;
        let mut info: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const _, &HSTRING::from("\\"), &mut info, &mut len).as_bool()
            || info.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let fixed = &*(info as *const VS_FIXEDFILEINFO);
        let (ms, ls) = (fixed.dwFileVersionMS, fixed.dwFileVersionLS);
        Some(format!("{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16))
    }
}

#[cfg(not(windows))]
pub fn file_version(_program: &Path) -> Option<String> {
    None
}

impl Installed {
    pub fn folder(&self) -> Option<PathBuf> {
        self.install_location
            .clone()
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| split_command(&self.uninstall_string).and_then(|(p, _)| p.parent().map(Path::to_path_buf)))
    }
}

#[cfg(windows)]
mod reg {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::*;

    pub struct Key(pub HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    pub fn open(parent: HKEY, path: &str, access: REG_SAM_FLAGS) -> Option<Key> {
        let mut key = HKEY::default();
        let path = HSTRING::from(path);
        (unsafe { RegOpenKeyExW(parent, &path, None, access, &mut key) } == ERROR_SUCCESS).then_some(Key(key))
    }

    pub fn subkeys(key: &Key) -> Vec<String> {
        let mut out = Vec::new();
        for index in 0.. {
            let mut name = vec![0u16; 512];
            let mut len = name.len() as u32;
            if unsafe { RegEnumKeyExW(key.0, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    /// A text value (REG_SZ, or REG_EXPAND_SZ expanded), or empty.
    pub fn text(key: &Key, sub: &str, name: &str) -> String {
        let sub = HSTRING::from(sub);
        let name = HSTRING::from(name);
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        let mut size = 0u32;
        if unsafe { RegGetValueW(key.0, &sub, &name, flags, None, None, Some(&mut size)) } != ERROR_SUCCESS || size == 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2) + 1];
        let mut bytes = (buffer.len() * 2) as u32;
        if unsafe { RegGetValueW(key.0, &sub, &name, flags, None, Some(buffer.as_mut_ptr() as *mut _), Some(&mut bytes)) } != ERROR_SUCCESS {
            return String::new();
        }
        let chars = (bytes as usize / 2).min(buffer.len());
        String::from_utf16_lossy(&buffer[..chars]).trim_end_matches('\0').to_string()
    }

    pub fn set_text(key: &Key, name: &str, value: &str) -> bool {
        let name = HSTRING::from(name);
        let data: Vec<u8> = value.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
        unsafe { RegSetValueExW(key.0, &name, None, REG_SZ, Some(&data)) == ERROR_SUCCESS }
    }

    pub fn delete(key: &Key, name: &str) {
        let name = HSTRING::from(name);
        unsafe {
            let _ = RegDeleteValueW(key.0, &name);
        }
    }
}

/// Every entry in the per-user installed apps list that has a name.
#[cfg(windows)]
pub fn installed_apps() -> Vec<Installed> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ};
    let Some(root) = reg::open(HKEY_CURRENT_USER, UNINSTALL, KEY_READ) else {
        return vec![];
    };
    reg::subkeys(&root)
        .into_iter()
        .map(|sub| Installed {
            display_name: reg::text(&root, &sub, "DisplayName"),
            display_version: reg::text(&root, &sub, "DisplayVersion"),
            install_location: Some(unquote(&reg::text(&root, &sub, "InstallLocation"))).filter(|s| !s.is_empty()).map(PathBuf::from),
            uninstall_string: reg::text(&root, &sub, "UninstallString"),
            quiet_uninstall_string: reg::text(&root, &sub, "QuietUninstallString"),
        })
        .filter(|i| !i.display_name.is_empty())
        .collect()
}

#[cfg(not(windows))]
pub fn installed_apps() -> Vec<Installed> {
    vec![]
}

/// Start with Windows: the per-user start-up entry, named after the product, that starts the hub in the tray.
#[cfg(windows)]
pub fn set_start_with_windows(name: &str, on: bool) -> Result<(), String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    let key = reg::open(HKEY_CURRENT_USER, RUN, KEY_SET_VALUE).ok_or("Windows' start-up list could not be opened.")?;
    if on {
        let exe = std::env::current_exe().map_err(|_| "The hub could not find its own program file.")?;
        if !reg::set_text(&key, name, &format!("\"{}\" --tray", exe.display())) {
            return Err("The hub could not be added to Windows' start-up list.".into());
        }
    } else {
        reg::delete(&key, name);
    }
    Ok(())
}

#[cfg(windows)]
pub fn starts_with_windows(name: &str) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ};
    reg::open(HKEY_CURRENT_USER, RUN, KEY_READ).is_some_and(|k| !reg::text(&k, "", name).is_empty())
}

#[cfg(target_os = "macos")]
pub fn set_start_with_windows(_name: &str, on: bool) -> Result<(), String> {
    mac::set_open_at_login(on)
}

#[cfg(target_os = "macos")]
pub fn starts_with_windows(_name: &str) -> bool {
    mac::opens_at_login()
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn set_start_with_windows(_name: &str, _on: bool) -> Result<(), String> {
    Err("Start with Windows works only on Windows.".into())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn starts_with_windows(_name: &str) -> bool {
    false
}

/// Whether a program with this file name is running from inside `folder` (for this person; other people's programs cannot be read and are
/// not counted).
#[cfg(windows)]
pub fn is_running(folder: &Path, program_file: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;

    let folder = folder.to_string_lossy().trim_end_matches('\\').to_ascii_lowercase();
    let wanted = program_file.to_ascii_lowercase();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more && !found {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase() == wanted {
                if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID) {
                    let mut path = vec![0u16; 1024];
                    let mut size = path.len() as u32;
                    if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(path.as_mut_ptr()), &mut size).is_ok() {
                        let full = String::from_utf16_lossy(&path[..size as usize]).to_ascii_lowercase();
                        found = full.starts_with(&format!("{folder}\\"));
                    }
                    let _ = CloseHandle(process);
                }
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

/// On a Mac: whether a program inside the app (its folder) is running.
#[cfg(target_os = "macos")]
pub fn is_running(app: &Path, _bundle_id: &str) -> bool {
    mac::is_running(app)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_running(_folder: &Path, _program_file: &str) -> bool {
    false
}

/// The makers (PCI vendor numbers) of this computer's graphics adapters, from Windows' own list (DXGI), without the software one Windows always
/// has. Asked once per run: it is local, sends nothing anywhere, and an adapter rarely comes or goes while the hub is open.
pub fn gpu_vendors() -> &'static [u32] {
    static VENDORS: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    VENDORS.get_or_init(read_gpu_vendors)
}

/// Whether one of the computer's graphics adapters is made by this maker ("10DE", as a catalog add-on names it).
pub fn has_gpu_from(vendor_hex: &str) -> bool {
    u32::from_str_radix(vendor_hex, 16).is_ok_and(|wanted| gpu_vendors().contains(&wanted))
}

#[cfg(windows)]
fn read_gpu_vendors() -> Vec<u32> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    for index in 0.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else { break };
        if let Ok(desc) = unsafe { adapter.GetDesc1() } {
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 && !out.contains(&desc.VendorId) {
                out.push(desc.VendorId);
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn read_gpu_vendors() -> Vec<u32> {
    vec![]
}

/// %ProgramData% (C:\ProgramData), from Windows itself rather than the environment.
#[cfg(windows)]
pub fn program_data() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const _));
        text.filter(|t| !t.is_empty()).map(PathBuf::from)
    }
}

#[cfg(not(windows))]
pub fn program_data() -> Option<PathBuf> {
    None
}

/// The most an add-on's version file may be. It holds one small JSON object.
const MOST_VERSION_FILE_BYTES: u64 = 4096;

/// The version an add-on's version.json says is installed ({"version": "1.0.0", ...}), or nothing when there is no such file or it is not
/// one: an add-on is taken to be installed only when this reads.
pub fn read_version_file(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_VERSION_FILE_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let version = value.get("version")?.as_str()?.trim().trim_start_matches('v').to_string();
    crate::version::key(&version).is_some().then_some(version)
}

/// An add-on's folder under %ProgramData%. The catalog's folder name has been checked to be one plain name (catalog.rs).
pub fn add_on_folder(folder_name: &str) -> Option<PathBuf> {
    program_data().map(|p| p.join(folder_name))
}

/// The version an add-on's folder says is installed, trusted only when the folder and its version.json are kept to this person, the system and
/// the administrators (`kept_to_me_or_system`). Any account can make folders and files under %ProgramData%, and by default add files to a
/// folder there, so one made or changed by another account could otherwise show the add-on as installed (or as up to date, hiding an update).
/// The add-on's installer locks its folder to the account that installed it.
pub fn add_on_version_in(folder: &Path) -> Option<String> {
    let file = folder.join("version.json");
    if !(kept_to_me_or_system(folder) && kept_to_me_or_system(&file)) {
        return None;
    }
    read_version_file(&file)
}

/// The rights that let an account change a file or folder, or what is in a folder: write or append data (add a file or a subfolder), delete
/// what is in it, delete it, change its permissions or owner, and the generic write and all.
#[cfg(windows)]
const CHANGE_RIGHTS: u32 = 0x0002 | 0x0004 | 0x0040 | 0x0001_0000 | 0x0004_0000 | 0x0008_0000 | 0x4000_0000 | 0x1000_0000;

/// Whether a file or folder is kept to the person running the hub, Windows itself (SYSTEM) and the Administrators group: one of them owns it,
/// and its permissions let no one else change it or add to it. A permission that only passes to things made inside it later (CREATOR OWNER)
/// is not counted. Any other kind of allowing permission, or none at all (anyone may change it), is refused.
#[cfg(windows)]
pub fn kept_to_me_or_system(path: &Path) -> bool {
    use std::ffi::c_void;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        // This person's own SID, from the hub's own token.
        let mut user_buffer = Vec::<u8>::new();
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut size = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
        user_buffer.resize(size as usize, 0);
        let got_user = size > 0 && GetTokenInformation(token, TokenUser, Some(user_buffer.as_mut_ptr() as *mut _), size, &mut size).is_ok();
        let _ = CloseHandle(token);
        if !got_user {
            return false;
        }
        let me = (*(user_buffer.as_ptr() as *const TOKEN_USER)).User.Sid;
        let trusted = |sid: PSID| IsWellKnownSid(sid, WinLocalSystemSid).as_bool() || IsWellKnownSid(sid, WinBuiltinAdministratorsSid).as_bool() || EqualSid(sid, me).is_ok();

        let mut owner = PSID::default();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        let name = HSTRING::from(path.as_os_str());
        let wanted = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        if GetNamedSecurityInfoW(&name, SE_FILE_OBJECT, wanted, Some(&mut owner), None, Some(&mut dacl), None, &mut descriptor).is_err() {
            return false;
        }
        let mut kept = trusted(owner) && !dacl.is_null();
        if kept {
            let mut info = ACL_SIZE_INFORMATION::default();
            kept = GetAclInformation(dacl, &mut info as *mut _ as *mut c_void, std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32, AclSizeInformation).is_ok();
            for index in 0..info.AceCount {
                if !kept {
                    break;
                }
                let mut ace: *mut c_void = std::ptr::null_mut();
                if GetAce(dacl, index, &mut ace).is_err() || ace.is_null() {
                    kept = false;
                    break;
                }
                let header = &*(ace as *const ACE_HEADER);
                // 0x08: inherit-only, so it does not apply to this file or folder itself.
                if header.AceFlags & 0x08 != 0 {
                    continue;
                }
                match header.AceType {
                    // Allowed: no one but this person, the system and the administrators may change it.
                    0 => {
                        let allowed = &*(ace as *const ACCESS_ALLOWED_ACE);
                        let sid = PSID(&allowed.SidStart as *const u32 as *mut c_void);
                        if allowed.Mask & CHANGE_RIGHTS != 0 && !trusted(sid) {
                            kept = false;
                        }
                    }
                    // Other kinds of allowing permission (object, callback, compound) are not expected on a file: refused.
                    4 | 5 | 9 | 11 => kept = false,
                    // Denying and auditing permissions take nothing away from what is checked here.
                    _ => {}
                }
            }
        }
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        kept
    }
}

#[cfg(not(windows))]
pub fn kept_to_me_or_system(_path: &Path) -> bool {
    false
}

/// Asks Windows to open an address with the person's own browser, or a folder in File Explorer (the same as opening it from the Start menu).
#[cfg(windows)]
pub fn shell_open(target: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Windows could not open it.".into())
    }
}

#[cfg(target_os = "macos")]
pub fn shell_open(target: &str) -> Result<(), String> {
    mac::open(target)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn shell_open(_target: &str) -> Result<(), String> {
    Err("Opening works only on Windows.".into())
}

/// Shows where an app is installed: its folder in File Explorer, or on a Mac the app itself, selected in the Finder.
pub fn show_install_place(place: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return mac::reveal(place);
    #[cfg(not(target_os = "macos"))]
    return shell_open(&place.to_string_lossy());
}

/// The program to start for an app installed in `folder`: its program file there, or on a Mac the app (its folder) itself.
pub fn program_in(folder: &Path, program_file: &str) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let _ = program_file;
        folder.to_path_buf()
    }
    #[cfg(not(target_os = "macos"))]
    folder.join(program_file)
}

/// On a Mac: opens the app as the Finder would.
#[cfg(target_os = "macos")]
pub fn launch(app: &Path) -> Result<(), String> {
    if !app.is_dir() {
        return Err("The app is not where it was installed any more. Reinstall it from the menu.".into());
    }
    mac::open(&app.to_string_lossy())
}

/// Starts a program from its own folder, on its own: the hub does not wait for it, and closing the hub does not close it.
#[cfg(not(target_os = "macos"))]
pub fn launch(program: &Path) -> Result<(), String> {
    let folder = program.parent().ok_or("The app's folder could not be found.")?;
    let mut command = std::process::Command::new(program);
    command.current_dir(folder);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: the app is not tied to the hub.
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command.spawn().map(|_| ()).map_err(|_| "Windows could not start the app.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_from_the_installed_apps_list_are_split() {
        assert_eq!(
            split_command(r#""C:\Users\a\AppData\Local\OpenExplainer\uninstall.exe""#),
            Some((PathBuf::from(r"C:\Users\a\AppData\Local\OpenExplainer\uninstall.exe"), vec![]))
        );
        assert_eq!(
            split_command(r#""C:\Program Files\x\unins000.exe" /SILENT"#),
            Some((PathBuf::from(r"C:\Program Files\x\unins000.exe"), vec!["/SILENT".into()]))
        );
        assert_eq!(split_command(r"C:\x\uninstall.exe /S"), Some((PathBuf::from(r"C:\x\uninstall.exe"), vec!["/S".into()])));
        assert_eq!(split_command(r#""C:\x\no-end"#), None);
        assert_eq!(unquote(r#""C:\Users\a\AppData\Local\OpenStage Author""#), r"C:\Users\a\AppData\Local\OpenStage Author");
    }

    #[test]
    #[cfg(not(target_os = "macos"))] // gives the app through Windows' installed apps list, which a Mac does not have; the same logic runs there
    fn an_app_is_found_by_the_name_windows_lists_and_its_folder_known() {
        let list = vec![
            Installed { display_name: "OpenStage Author".into(), install_location: Some(r"C:\A".into()), ..Default::default() },
            Installed { display_name: "OpenStage Capture Express".into(), uninstall_string: r#""C:\P\CE\unins000.exe""#.into(), ..Default::default() },
        ];
        assert_eq!(find_installed(&list, "openstage author").unwrap().folder(), Some(PathBuf::from(r"C:\A")));
        assert_eq!(find_installed(&list, "OpenStage Capture Express").unwrap().folder(), Some(PathBuf::from(r"C:\P\CE")));
        assert!(find_installed(&list, "OpenStage").is_none(), "a name must match whole");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn an_app_windows_no_longer_lists_is_found_in_its_usual_folder() {
        let base = std::env::temp_dir().join(format!("hub-found {}", std::process::id()));
        let tauri = base.join("PrismQDA");
        let inno = base.join("Programs").join("OpenStage Capture Express");
        for (folder, files) in [(&tauri, ["prismqda-app.exe", "uninstall.exe"]), (&inno, ["openstage-capture-express.exe", "unins000.exe"])] {
            std::fs::create_dir_all(folder).unwrap();
            for f in files {
                std::fs::write(folder.join(f), b"MZ").unwrap();
            }
        }
        let found = found_in(&base, "PrismQDA", "prismqda-app.exe").expect("its program is in its own folder");
        assert_eq!(found.folder(), Some(tauri.clone()));
        assert_eq!(found.uninstall_string, format!("\"{}\"", tauri.join("uninstall.exe").display()));
        assert_eq!(found_in(&base, "OpenStage Capture Express", "openstage-capture-express.exe").and_then(|f| f.folder()), Some(inno));
        // Its folder without its program, another app's name, or anything that is not one plain name: not installed.
        assert!(found_in(&base, "PrismQDA", "other.exe").is_none());
        assert!(found_in(&base, "Prism Survey", "prismsurvey-app.exe").is_none());
        for name in ["..", "PrismQDA\\..\\PrismQDA", "C:\\PrismQDA", " PrismQDA", ""] {
            assert!(found_in(&base, name, "prismqda-app.exe").is_none(), "{name}");
        }
        assert!(found_in(&base, "PrismQDA", "..\\PrismQDA\\prismqda-app.exe").is_none());
        // What Windows lists comes first.
        let listed = vec![Installed { display_name: "PrismQDA".into(), install_location: Some(PathBuf::from(r"C:\Listed")), ..Default::default() }];
        assert_eq!(find_app(&listed, "PrismQDA", "prismqda-app.exe").and_then(|f| f.folder()), Some(PathBuf::from(r"C:\Listed")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(windows)]
    fn a_programs_version_is_read_from_its_file() {
        // Windows' own programs carry a version; a file that is not a program has none.
        let notepad = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("notepad.exe");
        let v = file_version(&notepad).expect("notepad has a version");
        assert_eq!(v.split('.').count(), 3, "{v}");
        let not_a_program = std::env::temp_dir().join(format!("hub-version {}.exe", std::process::id()));
        std::fs::write(&not_a_program, b"MZ").unwrap();
        assert_eq!(file_version(&not_a_program), None);
        let _ = std::fs::remove_file(&not_a_program);
    }

    #[test]
    fn an_add_ons_version_file_is_read_and_anything_else_is_not() {
        let dir = std::env::temp_dir().join(format!("hub-version-file {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("version.json");
        let read = |text: &[u8]| {
            std::fs::write(&file, text).unwrap();
            read_version_file(&file)
        };
        assert_eq!(read(br#"{"version":"1.0.0","runtime":"12.4"}"#).as_deref(), Some("1.0.0"));
        assert_eq!(read(br#"{ "version": "v1.2.0-beta.3" }"#).as_deref(), Some("1.2.0-beta.3"));
        for bad in [&br#"{"version":"soon"}"#[..], br#"{"version":1}"#, br#"{}"#, b"not json", br#"["1.0.0"]"#] {
            assert_eq!(read(bad), None, "{}", String::from_utf8_lossy(bad));
        }
        let big = format!(r#"{{"version":"1.0.0","pad":"{}"}}"#, "x".repeat(MOST_VERSION_FILE_BYTES as usize));
        assert_eq!(read(big.as_bytes()), None, "too large to be a version file");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read_version_file(&file), None, "no file: not installed");
        assert_eq!(read_version_file(&dir), None, "a folder is not a version file");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!has_gpu_from("zz"), "a vendor number that is not one matches nothing");
    }

    #[cfg(windows)]
    #[test]
    fn a_version_file_counts_only_when_kept_to_this_person_and_the_system() {
        let dir = std::env::temp_dir().join(format!("hub-owned {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("version.json"), br#"{"version":"1.0.0"}"#).unwrap();
        assert!(kept_to_me_or_system(&dir), "a folder this person made, in their own temporary folder");
        assert_eq!(add_on_version_in(&dir).as_deref(), Some("1.0.0"));
        // Made by Windows itself (owner TrustedInstaller): not this person's, not SYSTEM's, not the Administrators'.
        assert!(!kept_to_me_or_system(Path::new(r"C:\Windows\System32\notepad.exe")));
        assert!(!kept_to_me_or_system(&dir.join("not there")));
        // The same folder once every user of the computer (BUILTIN\Users) may add files to it: refused, and its version file with it.
        let icacls = |args: &[&str]| std::process::Command::new("icacls").arg(&dir).args(args).output().unwrap().status.success();
        assert!(icacls(&["/grant", "*S-1-5-32-545:(OI)(CI)(W)"]));
        assert!(!kept_to_me_or_system(&dir), "Users may write to it");
        assert_eq!(add_on_version_in(&dir), None);
        // Only for things made in it later (inherit-only, as CREATOR OWNER is): it does not apply to the folder itself.
        assert!(icacls(&["/remove:g", "*S-1-5-32-545"]));
        assert!(kept_to_me_or_system(&dir));
        assert!(icacls(&["/grant", "*S-1-5-32-545:(OI)(CI)(IO)(W)"]));
        assert!(kept_to_me_or_system(&dir), "an inherit-only permission is not counted for the folder");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(add_on_version_in(&dir), None);
    }

    /// Prints this computer's graphics makers and %ProgramData%: cargo test -- --ignored --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore = "reads this computer's graphics adapters"]
    fn this_computers_graphics_makers_are_read() {
        println!("graphics makers: {:04X?}, ProgramData: {:?}", gpu_vendors(), program_data());
        assert!(program_data().is_some_and(|p| p.is_dir()));
    }

    /// Reads this computer's own list: cargo test -- --ignored --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore = "reads this computer's installed apps"]
    fn this_computers_installed_apps_are_read() {
        let list = installed_apps();
        // Only the suite's own entries are printed, not everything this person has installed.
        for i in list.iter().filter(|i| i.display_name.starts_with("Open") || i.display_name == "PDF Remediator") {
            println!("{} | {} | {:?} | {}", i.display_name, i.display_version, i.folder(), i.uninstall_string);
        }
        assert!(!list.is_empty());
    }
}
