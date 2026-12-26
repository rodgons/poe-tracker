// The Main window's own small choices, kept between runs (the old pages kept them in the web
// view's storage): the last section, "Current league only" and the Ascendancy inset folded.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub section: String,
    pub current_only: bool,
    pub asc_min: bool,
    /// the Corner panel's zoom
    pub zoom: f32,
    /// launches so far: the Corner panel's controls hint shows for the first few
    pub runs: u32,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { section: "tree".into(), current_only: true, asc_min: false, zoom: 1., runs: 0 }
    }
}

static PREFS: Mutex<Option<Prefs>> = Mutex::new(None);

fn path() -> Option<std::path::PathBuf> {
    Some(crate::platform::config_dir()?.join("ui.json"))
}

pub fn get() -> Prefs {
    let mut p = PREFS.lock().unwrap_or_else(|e| e.into_inner());
    p.get_or_insert_with(|| path().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()).clone()
}

pub fn update(f: impl FnOnce(&mut Prefs)) {
    let mut now = get();
    f(&mut now);
    if let Some(file) = path() {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, serde_json::to_vec_pretty(&now).unwrap_or_default());
    }
    *PREFS.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
}
