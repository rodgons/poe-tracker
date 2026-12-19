// The player's key binds (by default the panel hotkey Alt/Option+P, the Gem panel
// hotkey Alt/Option+G, the Guide panel hotkey Alt/Option+L, the zoom keys
// Alt/Option + = - 0 and panning Alt/Option + arrows). A listen-only hook observes
// them; while the game is in front the toggle (and, with the panel shown, zoom and pan)
// are also registered as OS hot keys, so the game never sees them. The game ignores
// modifiers, so without that ⌥P would also open its passive tree. Nothing is ever
// simulated or sent to the game. Each panel opens and closes only with its own hotkey.
use crate::locks::ReadWrite;
use rdev::{listen, EventType, Key};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU16, Ordering},
    mpsc::Sender,
    LazyLock, RwLock,
};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

use crate::Msg;

/// One key with its modifiers. `code` is the physical key as the web's
/// `KeyboardEvent.code` names it ("KeyP", "Digit0", "ArrowLeft"), so the Setup
/// window can record it and the hook can match it.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    pub code: String,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub meta: bool,
}

impl Bind {
    fn alt(code: &str) -> Bind {
        Bind { code: code.into(), alt: true, ctrl: false, shift: false, meta: false }
    }

    /// Alt, Ctrl or Cmd held with the key. While the game is in front a bind is the OS's
    /// hot key and the game never sees it: a bare key (or Shift + key, a capital letter)
    /// would vanish from the game, chat included.
    fn has_modifier(&self) -> bool {
        self.alt || self.ctrl || self.meta
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Binds {
    /// the Panel hotkey
    pub toggle: Bind,
    pub zoom_in: Bind,
    pub zoom_out: Bind,
    /// zoom back out to the whole spec
    pub zoom_whole: Bind,
    pub pan_left: Bind,
    pub pan_right: Bind,
    pub pan_up: Bind,
    pub pan_down: Bind,
    /// the Gem panel hotkey
    pub gem_toggle: Bind,
    /// the Guide panel hotkey
    pub guide_toggle: Bind,
}

impl Default for Binds {
    fn default() -> Self {
        Binds {
            toggle: Bind::alt("KeyP"),
            zoom_in: Bind::alt("Equal"),
            zoom_out: Bind::alt("Minus"),
            zoom_whole: Bind::alt("Digit0"),
            pan_left: Bind::alt("ArrowLeft"),
            pan_right: Bind::alt("ArrowRight"),
            pan_up: Bind::alt("ArrowUp"),
            pan_down: Bind::alt("ArrowDown"),
            gem_toggle: Bind::alt("KeyG"),
            guide_toggle: Bind::alt("KeyL"),
        }
    }
}

impl Binds {
    fn all(&self) -> [(&Bind, Msg); 10] {
        [
            (&self.toggle, Msg::Hotkey),
            (&self.zoom_in, Msg::Zoom(1)),
            (&self.zoom_out, Msg::Zoom(-1)),
            (&self.zoom_whole, Msg::Zoom(0)),
            (&self.pan_left, Msg::Pan(-1, 0)),
            (&self.pan_right, Msg::Pan(1, 0)),
            (&self.pan_up, Msg::Pan(0, -1)),
            (&self.pan_down, Msg::Pan(0, 1)),
            (&self.gem_toggle, Msg::GemHotkey),
            (&self.guide_toggle, Msg::GuideHotkey),
        ]
    }

    /// Refuses empty binds, binds without Alt, Ctrl or Cmd, and two actions on the same keys.
    pub fn check(&self) -> Result<(), String> {
        let all = self.all();
        for (i, (a, _)) in all.iter().enumerate() {
            if a.code.is_empty() {
                return Err(crate::i18n::tr("msg.bindNeeded", &[]));
            }
            if !a.has_modifier() {
                return Err(crate::i18n::tr("msg.bindNeedsModifier", &[]));
            }
            if all[..i].iter().any(|(b, _)| b == a) {
                return Err(crate::i18n::tr("msg.bindShared", &[]));
            }
        }
        Ok(())
    }
}

impl Binds {
    /// Binds saved before a modifier was required: each bare one goes back to its default,
    /// or all of them do if that would put two actions on the same keys. True when it changed.
    pub fn repair(&mut self) -> bool {
        if self.check().is_ok() {
            return false;
        }
        let d = Binds::default();
        let fields = [
            (&mut self.toggle, d.toggle),
            (&mut self.zoom_in, d.zoom_in),
            (&mut self.zoom_out, d.zoom_out),
            (&mut self.zoom_whole, d.zoom_whole),
            (&mut self.pan_left, d.pan_left),
            (&mut self.pan_right, d.pan_right),
            (&mut self.pan_up, d.pan_up),
            (&mut self.pan_down, d.pan_down),
            (&mut self.gem_toggle, d.gem_toggle),
            (&mut self.guide_toggle, d.guide_toggle),
        ];
        for (bind, default) in fields {
            if bind.code.is_empty() || !bind.has_modifier() {
                *bind = default;
            }
        }
        if self.check().is_err() {
            *self = Binds::default();
        }
        true
    }
}

static BINDS: LazyLock<RwLock<Binds>> = LazyLock::new(|| RwLock::new(Binds::default()));

/// Binds the OS is delivering as hot keys, bit i for `Binds::all()[i]`. The hook
/// leaves those alone so they don't fire twice.
static GRABBED: AtomicU16 = AtomicU16::new(0);

/// Bits of `Binds::all()`: the three panel toggles, then zoom and pan.
pub const TOGGLE: u16 = 1 | 1 << 8 | 1 << 9;
pub const VIEW: u16 = 0b1111_1110;

/// Swaps the binds the hook listens for; takes effect on the next key press.
pub fn set(binds: Binds) {
    *BINDS.write_ok() = binds;
}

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
    let grabbed = GRABBED.load(Ordering::Relaxed);
    let binds = BINDS.read_ok();
    let hit = binds
        .all()
        .into_iter()
        .enumerate()
        .find(|(i, (b, _))| grabbed & 1 << i != 0 && shortcut(b).as_ref() == Some(pressed))
        .map(|(_, (_, msg))| msg);
    hit
}

/// Registers the wanted binds (bits of `Binds::all()`) as OS hot keys and drops the
/// others. A bind the OS refuses (another app holds it, Wayland) stays with the hook.
/// Blocks on the main thread, so never call it from there.
pub fn grab(app: &AppHandle, want: u16) {
    let had = GRABBED.load(Ordering::Relaxed);
    if want == had {
        return;
    }
    let os = app.global_shortcut();
    let binds = BINDS.read_ok().clone();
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
    GRABBED.store(now, Ordering::Relaxed);
}

/// Drops every hot key and swaps in new binds; the next `grab` takes them.
pub fn rebind(app: &AppHandle, binds: Binds) {
    let _ = app.global_shortcut().unregister_all();
    GRABBED.store(0, Ordering::Relaxed);
    set(binds);
}

/// The web `KeyboardEvent.code` of a key; None for modifiers and unknown keys.
fn web_code(key: Key) -> Option<String> {
    let code = match key {
        Key::Alt | Key::AltGr | Key::ControlLeft | Key::ControlRight | Key::ShiftLeft | Key::ShiftRight => return None,
        Key::MetaLeft | Key::MetaRight | Key::Function | Key::Unknown(_) => return None,
        Key::Num0 => "Digit0",
        Key::Num1 => "Digit1",
        Key::Num2 => "Digit2",
        Key::Num3 => "Digit3",
        Key::Num4 => "Digit4",
        Key::Num5 => "Digit5",
        Key::Num6 => "Digit6",
        Key::Num7 => "Digit7",
        Key::Num8 => "Digit8",
        Key::Num9 => "Digit9",
        Key::Kp0 => "Numpad0",
        Key::Kp1 => "Numpad1",
        Key::Kp2 => "Numpad2",
        Key::Kp3 => "Numpad3",
        Key::Kp4 => "Numpad4",
        Key::Kp5 => "Numpad5",
        Key::Kp6 => "Numpad6",
        Key::Kp7 => "Numpad7",
        Key::Kp8 => "Numpad8",
        Key::Kp9 => "Numpad9",
        Key::KpPlus => "NumpadAdd",
        Key::KpMinus => "NumpadSubtract",
        Key::KpMultiply => "NumpadMultiply",
        Key::KpDivide => "NumpadDivide",
        Key::KpReturn => "NumpadEnter",
        Key::KpDelete => "NumpadDecimal",
        Key::LeftArrow => "ArrowLeft",
        Key::RightArrow => "ArrowRight",
        Key::UpArrow => "ArrowUp",
        Key::DownArrow => "ArrowDown",
        Key::LeftBracket => "BracketLeft",
        Key::RightBracket => "BracketRight",
        Key::BackQuote => "Backquote",
        Key::SemiColon => "Semicolon",
        Key::BackSlash => "Backslash",
        Key::Dot => "Period",
        Key::Return => "Enter",
        // the rest share their name: KeyA, F1, Escape, Tab, Space, Minus, Equal, Comma…
        other => return Some(format!("{other:?}")),
    };
    Some(code.into())
}

/// Whether a pressed key counts as the bound one; the keypad + and − also zoom.
fn same_key(bound: &str, pressed: &str) -> bool {
    bound == pressed
        || matches!((bound, pressed), ("Equal", "NumpadAdd") | ("Minus", "NumpadSubtract"))
}

pub fn spawn(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        // Tauri owns the main thread; without this rdev crashes on macOS on the first key.
        #[cfg(target_os = "macos")]
        rdev::set_is_main_thread(false);

        let (mut alt, mut ctrl, mut shift, mut meta) = (false, false, false, false);
        // Auto-repeat sends many presses while a key is held; count one per press.
        let mut held: Option<Key> = None;
        let result = listen(move |event| match event.event_type {
            EventType::KeyPress(Key::Alt | Key::AltGr) => alt = true,
            EventType::KeyRelease(Key::Alt | Key::AltGr) => alt = false,
            EventType::KeyPress(Key::ControlLeft | Key::ControlRight) => ctrl = true,
            EventType::KeyRelease(Key::ControlLeft | Key::ControlRight) => ctrl = false,
            EventType::KeyPress(Key::ShiftLeft | Key::ShiftRight) => shift = true,
            EventType::KeyRelease(Key::ShiftLeft | Key::ShiftRight) => shift = false,
            EventType::KeyPress(Key::MetaLeft | Key::MetaRight) => meta = true,
            EventType::KeyRelease(Key::MetaLeft | Key::MetaRight) => meta = false,
            EventType::KeyPress(key) => {
                if held == Some(key) {
                    return;
                }
                held = Some(key);
                let Some(code) = web_code(key) else { return };
                // the callback runs inside the OS hook: hand off and return at once
                let binds = BINDS.read_ok();
                let grabbed = GRABBED.load(Ordering::Relaxed);
                let hit = binds.all().into_iter().enumerate().find(|(i, (b, _))| {
                    grabbed & 1 << i == 0
                        && same_key(&b.code, &code)
                        && (b.alt, b.ctrl, b.shift, b.meta) == (alt, ctrl, shift, meta)
                });
                if let Some((_, (_, msg))) = hit {
                    let _ = tx.send(msg);
                }
            }
            EventType::KeyRelease(key) if held == Some(key) => held = None,
            _ => {}
        });
        if let Err(e) = result {
            eprintln!("key listener stopped: {e:?}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_codes_match_the_setup_window() {
        assert_eq!(web_code(Key::KeyP).as_deref(), Some("KeyP"));
        assert_eq!(web_code(Key::Num0).as_deref(), Some("Digit0"));
        assert_eq!(web_code(Key::LeftArrow).as_deref(), Some("ArrowLeft"));
        assert_eq!(web_code(Key::Equal).as_deref(), Some("Equal"));
        assert_eq!(web_code(Key::Escape).as_deref(), Some("Escape"));
        assert_eq!(web_code(Key::F5).as_deref(), Some("F5"));
        assert_eq!(web_code(Key::Alt), None);
    }

    #[test]
    fn binds_become_os_hot_keys() {
        let b = Binds::default();
        assert_eq!(shortcut(&b.toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyP)));
        assert_eq!(shortcut(&b.pan_left), Some(Shortcut::new(Some(Modifiers::ALT), Code::ArrowLeft)));
        assert_eq!(shortcut(&b.zoom_whole), Some(Shortcut::new(Some(Modifiers::ALT), Code::Digit0)));
        assert_eq!(shortcut(&b.gem_toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyG)));
        assert_eq!(shortcut(&b.guide_toggle), Some(Shortcut::new(Some(Modifiers::ALT), Code::KeyL)));
    }

    #[test]
    fn defaults_pass_and_shared_keys_fail() {
        assert!(Binds::default().check().is_ok());
        let mut b = Binds::default();
        b.gem_toggle = b.toggle.clone();
        assert!(b.check().is_err(), "the two panel hotkeys can't share keys");
        b.gem_toggle = Binds::default().gem_toggle;
        b.guide_toggle = b.gem_toggle.clone();
        assert!(b.check().is_err(), "nor can the Guide and Gem panel hotkeys");
        b.guide_toggle = Binds::default().guide_toggle;
        b.zoom_in = b.toggle.clone();
        assert!(b.check().is_err());
        b.zoom_in.code.clear();
        assert!(b.check().is_err());
    }

    #[test]
    fn a_bind_needs_alt_ctrl_or_cmd() {
        let bare = |code: &str, shift: bool| Bind { code: code.into(), alt: false, ctrl: false, shift, meta: false };
        for (bind, ok) in [
            (bare("KeyP", false), false),
            (bare("KeyP", true), false),
            (Bind { ctrl: true, ..bare("KeyP", false) }, true),
            (Bind { meta: true, ..bare("KeyP", true) }, true),
        ] {
            let b = Binds { toggle: bind, ..Binds::default() };
            assert_eq!(b.check().is_ok(), ok, "{:?}", (b.toggle.code, b.toggle.ctrl, b.toggle.shift, b.toggle.meta));
        }
    }

    #[test]
    fn saved_bare_binds_are_repaired() {
        let mut b = Binds::default();
        assert!(!b.repair(), "good binds stay");
        b.toggle = Bind { code: "KeyT".into(), alt: false, ctrl: false, shift: false, meta: false };
        b.zoom_in = Bind { code: "KeyZ".into(), alt: false, ctrl: true, shift: false, meta: false };
        assert!(b.repair());
        assert!(b.toggle == Binds::default().toggle, "the bare one goes back to its default");
        assert_eq!(b.zoom_in.code, "KeyZ", "the others keep the player's choice");
        // its default is taken by another custom bind: all go back
        let mut b = Binds { toggle: Bind { code: "KeyT".into(), alt: false, ctrl: false, shift: false, meta: false }, gem_toggle: Bind::alt("KeyP"), ..Binds::default() };
        assert!(b.repair());
        assert!(b.check().is_ok());
        assert!(b.gem_toggle == Binds::default().gem_toggle);
    }
}
