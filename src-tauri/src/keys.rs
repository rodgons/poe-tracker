// The key binds as OS hot keys while the game is in front (Tauri's global-shortcut plugin),
// so the game never sees them. The binds themselves and the listen-only hook live in
// poe_tracker_core::keys.
use poe_tracker_core::app::Msg;
use poe_tracker_core::keys::{self, Bind, Binds};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

pub use poe_tracker_core::keys::{set, spawn, TOGGLE, VIEW};

fn shortcut(b: &Bind) -> Option<Shortcut> {
    let code: Code = b.code.parse().ok()?;
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::ALT, b.alt);
    mods.set(Modifiers::CONTROL, b.ctrl);
    mods.set(Modifiers::SHIFT, b.shift);
    mods.set(Modifiers::META, b.meta);
    Some(Shortcut::new(Some(mods), code))
}

/// The message for a hot key the OS delivered, when it's one of the grabbed binds.
pub fn grabbed_message(pressed: &Shortcut) -> Option<Msg> {
    keys::grabbed_message_at(&keys::current(), |b| shortcut(b).as_ref() == Some(pressed))
}

/// Registers the wanted binds (bits of `Binds::all()`) as OS hot keys and drops the
/// others. A bind the OS refuses (another app holds it, Wayland) stays with the hook.
/// Blocks on the main thread, so never call it from there.
pub fn grab(app: &AppHandle, want: u16) {
    let had = keys::grabbed();
    if want == had {
        return;
    }
    let os = app.global_shortcut();
    let binds = keys::current();
    let mut now = had;
    for (i, (b, _)) in binds.all().iter().enumerate() {
        let bit = 1 << i;
        let Some(s) = shortcut(b) else { continue };
        if had & bit != 0 && want & bit == 0 {
            let _ = os.unregister(s);
            now &= !bit;
        } else if had & bit == 0 && want & bit != 0 && os.register(s).is_ok() {
            now |= bit;
        }
    }
    keys::set_grabbed(now);
}

/// Drops every hot key and swaps in new binds; the next `grab` takes them.
pub fn rebind(app: &AppHandle, binds: Binds) {
    let _ = app.global_shortcut().unregister_all();
    keys::set_grabbed(0);
    set(binds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_become_os_hot_keys() {
        let b = Binds::default();
        assert_eq!(shortcut(&b.toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyP)));
        assert_eq!(shortcut(&b.pan_left), Some(Shortcut::new(Some(Modifiers::ALT), Code::ArrowLeft)));
        assert_eq!(shortcut(&b.zoom_whole), Some(Shortcut::new(Some(Modifiers::ALT), Code::Digit0)));
        assert_eq!(shortcut(&b.gem_toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyG)));
        assert_eq!(shortcut(&b.guide_toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyL)));
    }
}
