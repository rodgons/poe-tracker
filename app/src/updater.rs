// Auto-update, the same as the Tauri app's so its last release updates straight into this one:
// the signed latest.json feed (releases, or the test-build feed when the owner's config folder
// has a `test-builds` file), minisign signatures against the same public key, and the same
// bundles (the macOS .app.tar.gz, the Windows NSIS installer, the Linux AppImage).
//
// At launch: a newer release is downloaded and installed, then the app restarts into it straight
// away unless a panel is showing; then the Main window and the tray offer the restart instead, so
// an update never takes a panel away mid-game. After that, every half hour: a newer version is
// only offered, and downloaded when the player asks. Any failure leaves this version running.
use crate::shell::{Shell, Ui};
use base64::Engine;
use poe_tracker_core::{i18n, locks::Locked};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

pub enum Status {
    /// downloaded and installed at launch: a restart is left
    Ready(String),
    /// found while the app runs: downloaded when the player asks
    Available(String),
    /// downloading this version
    Progress(String),
    Error(String),
}

const FEED: &str = "https://github.com/rodgons/poe-tracker/releases/latest/download/latest.json";
/// CI's rolling `test-builds` release, whose latest.json always names the newest build.
const TEST_FEED: &str = "https://github.com/rodgons/poe-tracker/releases/download/test-builds/latest.json";
/// tauri.conf.json's updater public key (minisign), base64 of the key file.
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDM3MEU5NEI4MTBBODE0QkUKUldTK0ZLZ1F1SlFPTjhuS1FxNEZKVVU4ZFpBbkZvd3BrcGxSdWFITVpRZFlEQ2VxZmtSVnYyOXgK";
/// How often the running app looks for a newer version.
const EVERY: Duration = Duration::from_secs(30 * 60);

#[derive(Deserialize)]
struct Feed {
    version: String,
    platforms: HashMap<String, Platform>,
}

#[derive(Deserialize, Clone)]
struct Platform {
    signature: String,
    url: String,
}

#[derive(Clone)]
pub struct Remote {
    pub version: String,
    url: String,
    signature: String,
}

/// The offer found while the app runs, kept to install when the player asks.
static OFFER: Mutex<Option<Remote>> = Mutex::new(None);

fn feed() -> &'static str {
    let tests = crate::platform::config_dir().is_some_and(|d| d.join("test-builds").exists());
    if tests {
        TEST_FEED
    } else {
        FEED
    }
}

fn os_arch() -> (&'static str, &'static str) {
    let os = if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    (os, arch)
}

fn targets() -> Vec<String> {
    let (os, arch) = os_arch();
    let installer = match os {
        "darwin" => "app",
        "windows" => "nsis",
        _ => "appimage",
    };
    let mut t = vec![format!("{os}-{arch}-{installer}"), format!("{os}-{arch}")];
    if os == "darwin" {
        t.push("darwin-universal".into());
    }
    t
}

fn newer(remote: &str, current: &str) -> bool {
    match (semver::Version::parse(remote.trim_start_matches('v')), semver::Version::parse(current)) {
        (Ok(r), Ok(c)) => r > c,
        _ => false,
    }
}

/// The feed's newer release for this machine, if there is one.
pub fn check() -> Result<Option<Remote>, String> {
    let resp = ureq::get(feed()).timeout(Duration::from_secs(30)).call().map_err(|e| e.to_string())?;
    let f: Feed = serde_json::from_reader(resp.into_reader()).map_err(|e| e.to_string())?;
    if !newer(&f.version, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let p = targets().into_iter().find_map(|t| f.platforms.get(&t).cloned()).ok_or("no build for this platform")?;
    Ok(Some(Remote { version: f.version.trim_start_matches('v').to_string(), url: p.url, signature: p.signature }))
}

fn decode_text(b64: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// The bytes are the release's own: checked against the signature with the app's public key.
pub fn verify(bytes: &[u8], signature: &str) -> Result<(), String> {
    let key = minisign_verify::PublicKey::decode(&decode_text(PUBKEY)?).map_err(|e| e.to_string())?;
    let sig = minisign_verify::Signature::decode(&decode_text(signature)?).map_err(|e| e.to_string())?;
    key.verify(bytes, &sig, true).map_err(|e| e.to_string())
}

fn download(r: &Remote) -> Result<Vec<u8>, String> {
    // the feeds link GitHub API assets, which answer with the asset's JSON description unless
    // asked for the file itself (as Tauri's updater asks)
    let resp = ureq::get(&r.url)
        .set("Accept", "application/octet-stream")
        .timeout(Duration::from_secs(600))
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes).map_err(|e| e.to_string())?;
    verify(&bytes, &r.signature)?;
    Ok(bytes)
}

#[cfg(target_os = "macos")]
fn install_bytes(bytes: &[u8]) -> Result<(), String> {
    use std::path::{Path, PathBuf};
    // …/POE Tracker.app/Contents/MacOS/poe-tracker
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app: PathBuf = exe.ancestors().nth(3).ok_or("not in an app bundle")?.to_path_buf();
    if app.extension().and_then(|e| e.to_str()) != Some("app") {
        return Err("not in an app bundle".into());
    }
    let parent = app.parent().ok_or("no folder")?;
    let stamp = std::process::id();
    let extract = parent.join(format!(".poe-tracker-update-{stamp}"));
    let backup = std::env::temp_dir().join(format!("poe-tracker-old-{stamp}.app"));
    let _ = std::fs::remove_dir_all(&extract);
    std::fs::create_dir_all(&extract).map_err(|e| e.to_string())?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(std::io::Cursor::new(bytes)));
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        // the archive holds "POE Tracker.app/…": its contents go in the new bundle
        let path: PathBuf = entry.path().map_err(|e| e.to_string())?.iter().skip(1).collect();
        if path.as_os_str().is_empty() {
            continue;
        }
        let to = extract.join(&path);
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        entry.unpack(&to).map_err(|e| e.to_string())?;
    }
    // rename can't cross volumes (the backup's in the temp folder): mv can, and only its exit
    // status says whether it did
    let move_ = |a: &Path, b: &Path| -> Result<(), String> {
        if std::fs::rename(a, b).is_ok() {
            return Ok(());
        }
        let status = std::process::Command::new("mv").arg(a).arg(b).status().map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("couldn't move {} to {} ({status})", a.display(), b.display()))
        }
    };
    if let Err(e) = move_(&app, &backup) {
        let _ = std::fs::remove_dir_all(&extract);
        return Err(e);
    }
    if let Err(e) = move_(&extract, &app) {
        let _ = move_(&backup, &app);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&backup);
    Ok(())
}

#[cfg(target_os = "windows")]
fn install_bytes(bytes: &[u8]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOW};
    let dir = std::env::temp_dir().join(format!("poe-tracker-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("POE Tracker-setup.exe");
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    // passive, as an update, and start the app again after (the installer closes this one)
    let params = wide(std::ffi::OsStr::new("/P /UPDATE /R /ARGS"));
    let open = wide(std::ffi::OsStr::new("open"));
    let path = wide(file.as_os_str());
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), path.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOW) };
    if r as isize <= 32 {
        return Err(format!("the installer didn't start ({})", r as isize));
    }
    poe_tracker_core::store::flush();
    std::process::exit(0);
}

#[cfg(target_os = "linux")]
fn install_bytes(bytes: &[u8]) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let target = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).ok_or("not running as an AppImage")?;
    let image: Vec<u8> = if bytes.starts_with(&[0x1f, 0x8b]) {
        // an AppImage in a .tar.gz
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(std::io::Cursor::new(bytes)));
        let mut found = None;
        for entry in archive.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            if entry.path().ok().is_some_and(|p| p.extension().is_some_and(|e| e == "AppImage")) {
                let mut v = Vec::new();
                std::io::Read::read_to_end(&mut entry, &mut v).map_err(|e| e.to_string())?;
                found = Some(v);
                break;
            }
        }
        found.ok_or("no AppImage in the update")?
    } else {
        bytes.to_vec()
    };
    if !image.starts_with(b"\x7fELF") {
        return Err("the update isn't an AppImage".into());
    }
    let tmp = target.with_extension("update");
    std::fs::write(&tmp, &image).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())
}

/// Starts the installed version and quits this one.
pub fn restart(cx: &mut gpui::App) {
    poe_tracker_core::store::flush();
    #[cfg(target_os = "linux")]
    if let Some(image) = std::env::var_os("APPIMAGE") {
        let _ = std::process::Command::new(image).spawn();
        cx.quit();
        return;
    }
    #[cfg(target_os = "macos")]
    if let Some(app) = std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|p| p.to_path_buf())) {
        let _ = std::process::Command::new("open").arg("-n").arg(&app).spawn();
        cx.quit();
        return;
    }
    cx.restart();
}

fn tray_labels(shell: &Shell) {
    shell.send(Ui::TrayLabels);
}

/// The launch check and the half-hourly one after it.
pub fn spawn(shell: Shell) {
    std::thread::spawn(move || {
        match check() {
            Ok(Some(r)) => match download(&r).and_then(|b| install_bytes(&b)) {
                Ok(()) => {
                    shell.state.locked().update_ready = Some(r.version.clone());
                    shell.send(Ui::Installed(r.version.clone()));
                    tray_labels(&shell);
                    return;
                }
                Err(e) => eprintln!("update to {} failed: {e}", r.version),
            },
            Ok(None) => {}
            Err(e) => eprintln!("update check failed: {e}"),
        }
        loop {
            std::thread::sleep(EVERY);
            let r = match check() {
                Ok(Some(r)) => r,
                Ok(None) => continue,
                Err(e) => {
                    eprintln!("update check failed: {e}");
                    continue;
                }
            };
            {
                let mut st = shell.state.locked();
                if st.update_offer.as_deref() == Some(r.version.as_str()) {
                    continue;
                }
                st.update_offer = Some(r.version.clone());
            }
            let v = r.version.clone();
            *OFFER.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            shell.send(Ui::Update(Status::Available(v)));
            tray_labels(&shell);
        }
    });
}

/// The player asked to update now: download and install the offered version, then restart
/// into it. (On Windows the installer closes the app itself.)
pub fn install(shell: Shell) {
    std::thread::spawn(move || {
        let Some(r) = OFFER.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
            shell.send(Ui::Update(Status::Error(i18n::tr("msg.noUpdate", &[]))));
            return;
        };
        shell.send(Ui::Update(Status::Progress(r.version.clone())));
        match download(&r).and_then(|b| install_bytes(&b)) {
            Ok(()) => shell.send(Ui::Restart),
            Err(e) => shell.send(Ui::Update(Status::Error(i18n::tr("msg.updateFailed", &[("error", &e)])))),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_version_updates() {
        assert!(newer("0.22.0", "0.21.1"));
        assert!(newer("v0.21.2", "0.21.1"));
        assert!(!newer("0.21.1", "0.21.1"));
        assert!(!newer("0.20.9", "0.21.1"));
    }

    #[test]
    fn the_public_key_reads() {
        assert!(minisign_verify::PublicKey::decode(&decode_text(PUBKEY).unwrap()).is_ok());
    }

    #[test]
    fn a_bad_signature_is_refused() {
        assert!(verify(b"not the release", "bm90IGEgc2lnbmF0dXJl").is_err());
    }
}
