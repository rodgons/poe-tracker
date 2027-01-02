// The toggle loop: hears the panel hot keys and the frontmost-app watcher, and decides which
// in-game panels show. Showing needs the game in front; hiding works from anywhere; leaving the
// game hides them all.
use crate::shell::{Shell, Ui};
use poe_tracker_core::app::{self as core, Msg};
use poe_tracker_core::{foreground, gamewin, keys, locks::Locked};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Whether any in-game panel shows: only then does the poll look for the game window.
static PANELS_SHOWN: AtomicBool = AtomicBool::new(false);

pub fn run(shell: Shell, rx: mpsc::Receiver<Msg>) {
    // never shown outside the game, so not at launch either: the tray icon says it's running
    let mut visible = false;
    let mut gems_visible = false;
    let mut guide_visible = false;
    let mut frontmost = foreground::frontmost_app();
    let mut last_permission = String::new();
    for msg in rx {
        let mut in_poe = foreground::is_poe(&frontmost);
        // the frontmost app is polled twice a second: a hotkey pressed just after switching
        // to the game asks again rather than being dropped
        if !in_poe && matches!(msg, Msg::Hotkey | Msg::GemHotkey | Msg::GuideHotkey) {
            frontmost = foreground::frontmost_app();
            in_poe = foreground::is_poe(&frontmost);
        }
        let mut moved_shown = false;
        match msg {
            Msg::Hotkey if in_poe || visible => visible = !visible,
            Msg::GemHotkey if in_poe || gems_visible => {
                gems_visible = !gems_visible;
                // opening it brings the gems up to date, at most once a minute
                if gems_visible {
                    core::import_gems(&shell, false);
                }
            }
            Msg::GuideHotkey if in_poe || guide_visible => guide_visible = !guide_visible,
            Msg::Zoom(step) if visible => {
                shell.send(Ui::Zoom(step));
                continue;
            }
            Msg::Pan(dx, dy) if visible => {
                shell.send(Ui::Pan(dx, dy));
                continue;
            }
            Msg::Frontmost(name, frame) => {
                let shown = visible || gems_visible || guide_visible;
                let moved = {
                    let mut st = shell.state.locked();
                    // the poll looks for the game window only while a panel shows; one sent just
                    // before a panel opened has none, so the frame found on opening stays
                    let frame = match frame {
                        _ if !shown => None,
                        None if foreground::is_poe(&name) => st.frame,
                        frame => frame,
                    };
                    let moved = st.frame != frame;
                    st.frame = frame;
                    moved
                };
                moved_shown = moved && shown;
                if name == frontmost && !moved_shown {
                    continue;
                }
                // leaving the game hides the panels; coming back doesn't reopen them
                if in_poe && !foreground::is_poe(&name) {
                    visible = false;
                    gems_visible = false;
                    guide_visible = false;
                }
                frontmost = name;
            }
            Msg::Rebind(binds) => shell.send(Ui::Rebind(*binds)),
            _ => continue,
        }
        let shown = visible || gems_visible || guide_visible;
        PANELS_SHOWN.store(shown, Ordering::Relaxed);
        // a panel opening needs the game window now, not at the next poll
        if shown && foreground::is_poe(&frontmost) {
            let missing = shell.state.locked().frame.is_none();
            if missing {
                let frame = gamewin::frontmost_frame();
                shell.state.locked().frame = frame;
            }
        }
        // take the binds from the game only while it's in front (zoom and pan only with the panel shown)
        let want = if foreground::is_poe(&frontmost) { keys::TOGGLE | if visible { keys::VIEW } else { 0 } } else { 0 };
        shell.send(Ui::Grab(want));
        shell.send(Ui::Panels([visible, gems_visible, guide_visible]));
        if moved_shown {
            shell.send(Ui::FrameMoved);
        }
        // the Corner panel and the Main window's permission banner
        let permission = crate::platform::permission().to_string();
        if permission != last_permission {
            last_permission = permission.clone();
            shell.send(Ui::Permission(permission));
        }
    }
}

pub fn poll_frontmost(tx: mpsc::Sender<Msg>) {
    loop {
        let app = foreground::frontmost_app();
        let frame = if PANELS_SHOWN.load(Ordering::Relaxed) && foreground::is_poe(&app) { gamewin::frontmost_frame() } else { None };
        if tx.send(Msg::Frontmost(app, frame)).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
