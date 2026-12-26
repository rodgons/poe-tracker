// The tray (menu bar) icon: open the Main window, Settings, an update when there's one, Quit.
// The app lives here: closing the Main window isn't quitting.
use crate::shell::{Shell, Ui};
use crate::text::{t, tf};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// What the menu says: the update item's (id, label) when there's one.
#[derive(Clone)]
pub struct Labels {
    pub open: String,
    pub settings: String,
    pub quit: String,
    pub update: Option<(&'static str, String)>,
}

impl Labels {
    pub fn now(ready: Option<&str>, offer: Option<&str>) -> Labels {
        let update = ready
            .map(|v| ("update", tf("tray.restartToUpdate", &[("version", &v)])))
            .or_else(|| offer.map(|v| ("update_now", tf("tray.updateNow", &[("version", &v)]))));
        Labels { open: t("tray.open"), settings: t("tray.settings"), quit: t("tray.quit"), update }
    }
}

struct Tray {
    _icon: TrayIcon,
    menu: Menu,
    open: MenuItem,
    settings: MenuItem,
    quit: MenuItem,
    update: Option<MenuItem>,
}

impl Tray {
    fn new(l: &Labels) -> Option<Tray> {
        let open = MenuItem::with_id("open", &l.open, true, None);
        let settings = MenuItem::with_id("settings", &l.settings, true, None);
        let quit = MenuItem::with_id("quit", &l.quit, true, None);
        let menu = Menu::with_items(&[&open, &settings, &PredefinedMenuItem::separator(), &quit]).ok()?;
        let img = image::load_from_memory(include_bytes!("../icons/64x64.png")).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        let icon = Icon::from_rgba(img.into_raw(), w, h).ok()?;
        let tray = TrayIconBuilder::new().with_icon(icon).with_tooltip("POE Tracker").with_menu(Box::new(menu.clone())).build().map_err(|e| eprintln!("no tray icon: {e}")).ok()?;
        let mut t = Tray { _icon: tray, menu, open, settings, quit, update: None };
        t.set(l);
        Some(t)
    }

    fn set(&mut self, l: &Labels) {
        self.open.set_text(&l.open);
        self.settings.set_text(&l.settings);
        self.quit.set_text(&l.quit);
        match (&l.update, &self.update) {
            (Some((id, text)), Some(item)) if item.id().as_ref() == *id => item.set_text(text),
            (Some((id, text)), _) => {
                if let Some(old) = self.update.take() {
                    let _ = self.menu.remove(&old);
                }
                let item = MenuItem::with_id(*id, text, true, None);
                let _ = self.menu.insert(&item, 0);
                self.update = Some(item);
            }
            (None, Some(_)) => {
                if let Some(old) = self.update.take() {
                    let _ = self.menu.remove(&old);
                }
            }
            (None, None) => {}
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    use std::cell::RefCell;
    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    }
    /// On the main thread, which runs the event loop the icon needs.
    pub fn start(l: Labels) {
        TRAY.with(|t| *t.borrow_mut() = Tray::new(&l));
    }
    pub fn set(l: Labels) {
        TRAY.with(|t| {
            if let Some(t) = t.borrow_mut().as_mut() {
                t.set(&l)
            }
        });
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::sync::{mpsc, Mutex};
    static TX: Mutex<Option<mpsc::Sender<Labels>>> = Mutex::new(None);
    /// On a GTK thread of its own: the icon is an AppIndicator, which GTK drives.
    pub fn start(l: Labels) {
        let (tx, rx) = mpsc::channel::<Labels>();
        *TX.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        std::thread::spawn(move || {
            if gtk::init().is_err() {
                eprintln!("no tray icon: GTK didn't start");
                return;
            }
            let Some(mut tray) = Tray::new(&l) else { return };
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                while let Ok(l) = rx.try_recv() {
                    tray.set(&l);
                }
                gtk::glib::ControlFlow::Continue
            });
            gtk::main();
        });
    }
    pub fn set(l: Labels) {
        if let Some(tx) = TX.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(l);
        }
    }
}

pub use imp::{set, start};

/// Hands the menu's clicks to the UI thread.
pub fn listen(shell: Shell) {
    std::thread::spawn(move || {
        for e in MenuEvent::receiver().iter() {
            let id: &str = e.id().as_ref();
            let which = match id {
                "open" => "open",
                "settings" => "settings",
                "quit" => "quit",
                "update" => "update",
                "update_now" => "update_now",
                _ => continue,
            };
            shell.send(Ui::Tray(which));
        }
    });
}
