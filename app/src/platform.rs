// What differs per OS outside the windows: where settings live, the Input Monitoring permission
// (macOS), and opening System Settings at it.

/// The app's config folder, the same one the Tauri app used: <config dir>/com.rodgons.poetracker.
pub fn config_dir() -> Option<std::path::PathBuf> {
    Some(dirs::config_dir()?.join(IDENTIFIER))
}

pub const IDENTIFIER: &str = "com.rodgons.poetracker";

pub fn permission() -> &'static str {
    #[cfg(target_os = "macos")]
    return crate::macos::listen_permission();
    #[cfg(not(target_os = "macos"))]
    return "not needed";
}

/// Opens System Settings at Input Monitoring, where the player allows the key hook.
pub fn open_input_monitoring() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent").spawn();
}
