// The key binds as OS hot keys while the game is in front, so the game never sees them. The
// binds themselves and the listen-only hook live in poe_tracker_core::keys. GPUI's main thread
// registers them (macOS and Windows deliver hot keys to the thread with the event loop).
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use poe_tracker_core::app::Msg;
use poe_tracker_core::keys::{self, Bind, Binds};
use std::cell::RefCell;
use std::sync::mpsc::Sender;

thread_local! {
    static MANAGER: RefCell<Option<GlobalHotKeyManager>> = const { RefCell::new(None) };
}

pub fn shortcut(b: &Bind) -> Option<HotKey> {
    let code: Code = b.code.parse().ok()?;
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::ALT, b.alt);
    mods.set(Modifiers::CONTROL, b.ctrl);
    mods.set(Modifiers::SHIFT, b.shift);
    mods.set(Modifiers::META, b.meta);
    Some(HotKey::new(Some(mods), code))
}

fn with<R>(f: impl FnOnce(&GlobalHotKeyManager) -> R) -> Option<R> {
    MANAGER.with(|m| {
        let mut m = m.borrow_mut();
        if m.is_none() {
            *m = GlobalHotKeyManager::new().map_err(|e| eprintln!("no OS hot keys: {e}")).ok();
        }
        m.as_ref().map(f)
    })
}

/// Registers the wanted binds (bits of `Binds::all()`) as OS hot keys and drops the others. A
/// bind the OS refuses (another app holds it, Wayland) stays with the hook. Call on the main thread.
pub fn grab(want: u16) {
    let had = keys::grabbed();
    if want == had {
        return;
    }
    let binds = keys::current();
    let mut now = had;
    with(|os| {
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
    });
    keys::set_grabbed(now);
}

/// Drops every hot key and swaps in new binds; the next `grab` takes them.
pub fn rebind(binds: Binds) {
    let old = keys::current();
    let had = keys::grabbed();
    with(|os| {
        for (i, (b, _)) in old.all().iter().enumerate() {
            if had & (1 << i) != 0 {
                if let Some(s) = shortcut(b) {
                    let _ = os.unregister(s);
                }
            }
        }
    });
    keys::set_grabbed(0);
    keys::set(binds);
}

/// Hands the hot keys the OS delivers to the toggle loop.
pub fn listen(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        for e in GlobalHotKeyEvent::receiver().iter() {
            if e.state != HotKeyState::Pressed {
                continue;
            }
            if let Some(msg) = keys::grabbed_message_at(&keys::current(), |b| shortcut(b).is_some_and(|h| h.id() == e.id)) {
                if tx.send(msg).is_err() {
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_become_os_hot_keys() {
        let b = Binds::default();
        assert_eq!(shortcut(&b.toggle), Some(HotKey::new(Some(Modifiers::ALT), Code::KeyP)));
        assert_eq!(shortcut(&b.pan_left), Some(HotKey::new(Some(Modifiers::ALT), Code::ArrowLeft)));
        assert_eq!(shortcut(&b.zoom_whole), Some(HotKey::new(Some(Modifiers::ALT), Code::Digit0)));
        assert_eq!(shortcut(&b.gem_toggle), Some(HotKey::new(Some(Modifiers::ALT), Code::KeyG)));
        assert_eq!(shortcut(&b.guide_toggle), Some(HotKey::new(Some(Modifiers::ALT), Code::KeyL)));
    }
}
