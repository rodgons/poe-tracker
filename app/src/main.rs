// POE Tracker: a corner panel showing the next passive points of a Path of Building tree spec,
// toggled by the panel hotkey (Alt/Option+P) while Path of Exile is frontmost, via a listen-only
// key hook. Nothing here ever sends input to the game.
//
// This crate is the GPUI shell: windows, panels, tray, hot keys and updater. What the app knows
// and does lives in poe_tracker_core; `shell::Shell` is its `Host`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod build_sec;
mod guide_parts;
mod guide_sec;
mod hotkeys;
mod icons;
mod images;
#[cfg(target_os = "macos")]
mod macos;
mod main_window;
mod minitree;
mod native;
mod panels;
mod platform;
mod prefs;
mod sections;
mod settings_sec;
mod shell;
mod text;
mod theme;
mod tip;
mod toggle;
mod tray;
mod treeart;
mod updater;
mod widgets;

use futures::StreamExt;
use gpui::{px, size, App, AppContext, Bounds, WindowBounds, WindowHandle, WindowOptions};
use main_window::{Main, Root, Section};
use poe_tracker_core::app as core;
use poe_tracker_core::{foreground, keys, locks::Locked, store};
use serde::{Deserialize, Serialize};
use shell::{Shell, Ui};
use std::sync::{mpsc, Arc, Mutex};

/// The Main window's size and position, kept between runs (never whether it's showing).
#[derive(Serialize, Deserialize, Clone, Copy)]
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn frame_file() -> Option<std::path::PathBuf> {
    Some(platform::config_dir()?.join("main-window.json"))
}

/// Writes the frame once the player stops moving or sizing the window: a drag reports a new
/// frame on every step.
fn keep_frame(f: Frame) {
    /// the latest frame, whether it changed in the last half second, and whether a writer waits
    static PENDING: Mutex<(Option<Frame>, bool, bool)> = Mutex::new((None, false, false));
    let mut p = PENDING.locked();
    p.0 = Some(f);
    p.1 = true;
    if std::mem::replace(&mut p.2, true) {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let mut p = PENDING.locked();
        // still moving: wait for it to settle
        if std::mem::replace(&mut p.1, false) {
            continue;
        }
        p.2 = false;
        let Some(f) = p.0.take() else { return };
        drop(p);
        if let Some(file) = frame_file() {
            let _ = store::write_atomic(&file, &serde_json::to_vec(&f).unwrap_or_default());
        }
        return;
    });
}

fn saved_frame() -> Option<Frame> {
    let f: Frame = serde_json::from_slice(&std::fs::read(frame_file()?).ok()?).ok()?;
    (f.w >= 820. && f.h >= 560. && f.w < 10000. && f.h < 10000.).then_some(f)
}

fn open_main(shell: &Shell, section: Option<&str>, cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        macos::set_dock_icon(true);
        macos::activate();
    }
    if let Some((handle, main)) = main_window(cx) {
        let ok = handle
            .update(cx, |_, window, cx| {
                window.activate_window();
                if let Some(s) = section.and_then(Section::from) {
                    main.update(cx, |m, cx| m.show(s, window, cx));
                }
            })
            .is_ok();
        if ok {
            return;
        }
    }
    // where the player left it, while a screen is still there: not off-screen after a monitor's
    // unplugged (100 × 20 of its title bar, at least, on some screen)
    let on_screen = |b: &Bounds<gpui::Pixels>| {
        let bar = Bounds { origin: b.origin, size: size(b.size.width, px(40.)) };
        cx.displays().iter().any(|d| {
            let i = d.bounds().intersect(&bar);
            i.size.width >= px(100.) && i.size.height >= px(20.)
        })
    };
    let saved = saved_frame().map(|f| Bounds { origin: gpui::point(px(f.x), px(f.y)), size: size(px(f.w), px(f.h)) });
    let bounds = match saved.filter(on_screen) {
        Some(b) => b,
        None => Bounds::centered(None, size(px(1180.), px(800.)), cx),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions { title: Some("POE Tracker".into()), ..Default::default() }),
        window_min_size: Some(size(px(820.), px(560.))),
        focus: true,
        show: true,
        app_id: Some(platform::IDENTIFIER.into()),
        ..Default::default()
    };
    let shell = shell.clone();
    let section = section.map(str::to_string);
    let opened = cx.open_window(options, move |window, cx| {
        let main = cx.new(|cx| Main::new(shell.clone(), window, cx));
        if let Some(s) = section.as_deref().and_then(Section::from) {
            main.update(cx, |m, cx| m.show(s, window, cx));
        }
        let tip = main.read(cx).tip.clone();
        // the size and position, as the player leaves them
        main.update(cx, |_, cx| {
            cx.observe_window_bounds(window, |_, window, _| {
                if let WindowBounds::Windowed(b) = window.window_bounds() {
                    keep_frame(Frame { x: b.origin.x.into(), y: b.origin.y.into(), w: b.size.width.into(), h: b.size.height.into() });
                }
            })
            .detach();
        });
        // closing it destroys it; the tray makes it again. An editor left open closes with it,
        // as if closed without saving
        let s = shell.clone();
        window.on_window_should_close(cx, move |_, cx| {
            core::close_editor(&mut s.state.locked());
            // its pictures go with it (the graphics card's copies go with the window)
            images::forget_made();
            // the Dock icon goes once the window has closed, not while it's closing
            #[cfg(target_os = "macos")]
            cx.defer(|_| macos::set_dock_icon(false));
            #[cfg(not(target_os = "macos"))]
            let _ = cx;
            true
        });
        cx.new(|_| Root { main, tip })
    });
    opened.detach();
}

fn main() {
    env_logger::init();
    // On a Wayland session, run under XWayland so the panels can sit on top and the X11 key
    // hook sees keys going to the game (an X11 client).
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::remove_var("WAYLAND_DISPLAY");
    }
    let Some(dir) = platform::config_dir() else {
        eprintln!("no config folder");
        return;
    };
    let state = core::launch(store::path(dir), env!("CARGO_PKG_VERSION"));
    let first_run = state.saved.build.is_none();
    let show_whats_new = !state.whats_new.is_empty();
    prefs::update(|p| p.runs += 1);
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<Ui>();
    let (keys_tx, keys_rx) = mpsc::channel();
    let shell = Shell { state: Arc::new(Mutex::new(state)), tx, keys: Arc::new(Mutex::new(Some(keys_tx.clone()))) };
    core::upgrade_build(shell.clone());
    {
        let s = shell.clone();
        images::on_loaded(move || s.send(Ui::Images));
    }

    // the app lives in the tray: closing its last window isn't quitting
    let app = gpui_platform::application().with_quit_mode(gpui::QuitMode::Explicit);
    // macOS: opening the app again while it runs (Finder, Launchpad, Spotlight, the Dock)
    // opens the Main window
    {
        let s = shell.clone();
        app.on_reopen(move |cx| open_main(&s, None, cx));
    }
    app.run(move |cx: &mut App| {
        theme::load_fonts(cx);
        widgets::bind_keys(cx);
        // the log's last points and steps reach the disk before the app goes
        cx.on_app_quit(|_| {
            store::flush();
            async {}
        })
        .detach();
        // opening the app opens the Main window, as any app does; it stays in the tray after
        // closing. Not over the game, though: a restart to update mid-game stays out of the way,
        // unless there's something to tell (first run, What's new, a missing permission).
        let open_at_launch = first_run || show_whats_new || platform::permission().contains("NOT") || !foreground::is_poe(&foreground::frontmost_app());
        #[cfg(target_os = "macos")]
        {
            if !open_at_launch {
                macos::set_dock_icon(false);
            }
            macos::request_listen_permission();
        }
        let labels = {
            let st = shell.state.locked();
            tray::Labels::now(st.update_ready.as_deref(), st.update_offer.as_deref())
        };
        tray::start(labels);
        tray::listen(shell.clone());
        if open_at_launch {
            open_main(&shell, None, cx);
        }

        keys::spawn(keys_tx.clone());
        hotkeys::listen(keys_tx.clone());
        {
            let tx = keys_tx.clone();
            std::thread::spawn(move || toggle::poll_frontmost(tx));
        }
        {
            let s = shell.clone();
            std::thread::spawn(move || toggle::run(s, keys_rx));
        }
        {
            let s = shell.clone();
            std::thread::spawn(move || core::follow_log(s));
        }
        updater::spawn(shell.clone());
        // a development aid: every panel shown at launch, to look at them without the game
        #[cfg(debug_assertions)]
        // (POE_TRACKER_PANELS=corner, gems or guide shows that one alone)
        if let Some(only) = std::env::var_os("POE_TRACKER_PANELS") {
            let only = only.to_string_lossy();
            let all = !["corner", "gems", "guide"].contains(&only.as_ref());
            shell.send(Ui::Panels([all || only == "corner", all || only == "gems", all || only == "guide"]));
        }

        let s = shell.clone();
        cx.spawn(async move |cx| {
            while let Some(msg) = rx.next().await {
                let s = s.clone();
                cx.update(|cx| on_ui(&s, msg, cx));
            }
        })
        .detach();
    });
}

fn main_window(cx: &mut App) -> Option<(WindowHandle<Root>, gpui::Entity<Main>)> {
    let w = cx.windows().into_iter().find_map(|w| w.downcast::<Root>())?;
    let main = w.read(cx).ok()?.main.clone();
    Some((w, main))
}

fn on_ui(shell: &Shell, msg: Ui, cx: &mut App) {
    let main = main_window(cx);
    match msg {
        Ui::Event(e) => {
            use poe_tracker_core::app::Event;
            match &e {
                Event::Plan(v) => {
                    let v = v.clone();
                    panels::each(cx, |p, _, cx| {
                        p.set_plan(v.clone());
                        cx.notify();
                    });
                }
                Event::Gems | Event::Guide | Event::Binds(_) | Event::Language(_) => panels::each(cx, |p, _, cx| p.reload(cx)),
                _ => {}
            }
            if let Event::Language(_) = &e {
                tray_labels(shell);
            }
            if let Some((w, m)) = main {
                let _ = w.update(cx, |_, window, cx| m.update(cx, |m, cx| m.on_event(e, window, cx)));
            }
        }
        Ui::OpenMain(section) => open_main(shell, section, cx),
        Ui::Images => {
            if let Some((_, m)) = main {
                m.update(cx, |_, cx| cx.notify());
            }
            panels::each(cx, |_, _, cx| cx.notify());
        }
        Ui::Panels(shown) => panels::set_shown(shown, shell, cx),
        Ui::Zoom(step) => panels::each(cx, |p, _, cx| p.zoom(step, cx)),
        Ui::Pan(dx, dy) => panels::each(cx, |p, _, cx| p.pan(dx, dy, cx)),
        Ui::Grab(want) => hotkeys::grab(want),
        Ui::Rebind(binds) => hotkeys::rebind(binds),
        Ui::FrameMoved => panels::reposition(shell, cx),
        Ui::Permission(p) => {
            panels::each(cx, |panel, _, cx| panel.set_permission(p.clone(), cx));
            if let Some((_, m)) = main {
                m.update(cx, |m, cx| {
                    m.permission = p.clone();
                    cx.notify();
                });
            }
        }
        Ui::Tray(id) => match id {
            "open" => open_main(shell, None, cx),
            "settings" => open_main(shell, Some("settings"), cx),
            "update" => updater::restart(cx),
            "update_now" => updater::install(shell.clone()),
            "quit" => cx.quit(),
            _ => {}
        },
        Ui::TrayLabels => tray_labels(shell),
        Ui::Installed(v) => {
            // restart into it now, unless a panel shows
            if !panels::any_shown(cx) {
                updater::restart(cx);
                return;
            }
            if let Some((_, m)) = main {
                m.update(cx, |m, cx| m.on_update(updater::Status::Ready(v), cx));
            }
        }
        Ui::Restart => updater::restart(cx),
        Ui::Update(s) => {
            if let Some((_, m)) = main {
                m.update(cx, |m, cx| m.on_update(s, cx));
            }
        }
    }
}

fn tray_labels(shell: &Shell) {
    let st = shell.state.locked();
    tray::set(tray::Labels::now(st.update_ready.as_deref(), st.update_offer.as_deref()));
}
