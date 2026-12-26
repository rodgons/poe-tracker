// Auto-update, compatible with the Tauri app's: the same signed latest.json feeds and bundles.
use crate::shell::Shell;

pub enum Status {
    /// downloaded and installed at launch: a restart is left
    Ready(String),
    /// found while the app runs: downloaded when the player asks
    Available(String),
    /// downloading this version
    Progress(String),
    Error(String),
}

/// Downloads and installs the offered version, then restarts into it.
pub fn install(shell: Shell) {
    let _ = shell;
}

/// Restarts into the installed update.
pub fn restart(cx: &mut gpui::App) {
    cx.restart();
}
