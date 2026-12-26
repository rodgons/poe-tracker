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
mod icons;
mod images;
mod main_window;
mod minitree;
mod platform;
mod prefs;
mod sections;
mod settings_sec;
mod shell;
mod text;
mod theme;
mod tip;
mod treeart;
mod updater;
mod widgets;

use futures::StreamExt;
use gpui::{prelude::*, px, size, App, AppContext, Bounds, WindowBounds, WindowHandle, WindowOptions};
use main_window::{Main, Root, Section};
use poe_tracker_core::app as core;
use poe_tracker_core::{locks::Locked, store};
use shell::{Shell, Ui};
use std::sync::{Arc, Mutex};

/// The Main window while it's open.
struct Windows {
    main: Option<(WindowHandle<Root>, gpui::Entity<Main>)>,
}

impl gpui::Global for Windows {}

fn open_main(shell: &Shell, section: Option<&str>, cx: &mut App) {
    if let Some((handle, main)) = cx.global::<Windows>().main.clone() {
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
    let bounds = Bounds::centered(None, size(px(1180.), px(800.)), cx);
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
        let main = cx.new(|cx| Main::new(shell, window, cx));
        if let Some(s) = section.as_deref().and_then(Section::from) {
            main.update(cx, |m, cx| m.show(s, window, cx));
        }
        let tip = main.read(cx).tip.clone();
        cx.new(|_| Root { main, tip })
    });
    opened.detach();
}

fn main() {
    env_logger::init();
    let Some(dir) = platform::config_dir() else {
        eprintln!("no config folder");
        return;
    };
    let path = store::path(dir);
    let state = core::launch(path, env!("CARGO_PKG_VERSION"));
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<Ui>();
    let shell = Shell { state: Arc::new(Mutex::new(state)), tx, keys: Default::default() };
    core::upgrade_build(shell.clone());
    {
        let s = shell.clone();
        images::on_loaded(move || s.send(Ui::Images));
    }
    {
        let s = shell.clone();
        std::thread::spawn(move || core::follow_log(s));
    }

    gpui_platform::application().run(move |cx: &mut App| {
        theme::load_fonts(cx);
        widgets::bind_keys(cx);
        cx.set_global(Windows { main: None });
        let first_run = shell.state.locked().saved.build.is_none();
        let _ = first_run;
        open_main(&shell, None, cx);
        let s = shell.clone();
        cx.spawn(async move |cx| {
            while let Some(msg) = rx.next().await {
                let s = s.clone();
                let _ = cx.update(|cx| on_ui(&s, msg, cx));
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
    cx.global_mut::<Windows>().main = main.clone();
    match msg {
        Ui::Event(e) => {
            if let Some((w, m)) = main {
                let _ = w.update(cx, |_, window, cx| m.update(cx, |m, cx| m.on_event(e, window, cx)));
            }
        }
        Ui::OpenMain(section) => open_main(shell, section, cx),
        Ui::Images => {
            if let Some((_, m)) = main {
                m.update(cx, |_, cx| cx.notify());
            }
        }
        Ui::Key(_) => {}
        Ui::Update(s) => {
            if let Some((_, m)) = main {
                m.update(cx, |m, cx| m.on_update(s, cx));
            }
        }
    }
}
