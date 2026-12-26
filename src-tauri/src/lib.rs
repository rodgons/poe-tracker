// A corner panel showing the next passive points of a Path of Building tree spec,
// toggled by the panel hotkey (Alt/Option+P) while Path of Exile is frontmost,
// via a listen-only key hook. Nothing here ever sends input to the game.
//
// This crate is the Tauri shell: windows, panels, tray, updater and the commands the pages
// call. What the app knows and does lives in poe_tracker_core; `Shell` is its `Host`.
use poe_tracker_core::app::{self as core, AppState, Event, Host, Msg};
use poe_tracker_core::{changelog, foreground, gamewin, guide, i18n, locks::Locked, placement, poeapi, store, tree};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Mutex,
    },
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, State, WebviewWindow,
};

mod keys;
#[cfg(target_os = "macos")]
mod macos;

/// The app as poe_tracker_core sees it: the state, and the windows to tell.
#[derive(Clone)]
struct Shell(AppHandle);

impl Host for Shell {
    fn state(&self) -> &AppState {
        self.0.state::<AppState>().inner()
    }

    fn emit(&self, event: Event) {
        let app = &self.0;
        match event {
            Event::Gems => drop(app.emit("gems", ())),
            Event::Items => drop(app.emit("items", ())),
            Event::Guide => drop(app.emit("guide", ())),
            // The two events need different names: a page's global `listen` hears an event sent
            // to any window, so a shared name let the Main window's empty one blank the Corner panel.
            Event::Plan(view) => {
                let _ = app.emit_to("corner", "plan", view);
                let _ = app.emit_to("main", "points_changed", ());
            }
            Event::Loadouts(list) => drop(app.emit("loadouts", list)),
            Event::Binds(binds) => {
                let _ = app.state::<KeyTx>().0.locked().send(Msg::Rebind(Box::new(binds.clone())));
                let _ = app.emit("binds", &binds);
            }
            Event::Language(lang) => {
                translate_tray(app);
                let _ = app.emit("language", &lang);
            }
            Event::Resynced(message) => emit_main(app, "resynced", message),
            Event::ResyncError(error) => emit_main(app, "resync_error", error),
        }
    }

    fn open_main(&self, section: Option<&'static str>) {
        let handle = self.0.clone();
        let _ = self.0.run_on_main_thread(move || open_main(&handle, section));
    }
}

fn shell(app: &AppHandle) -> Shell {
    Shell(app.clone())
}

/// The update found while the app runs, kept to install when the player asks
/// (`App::update_offer` holds its version).
struct Offer(Mutex<Option<tauri_plugin_updater::Update>>);

/// Where key presses go: the toggle loop.
struct KeyTx(Mutex<mpsc::Sender<Msg>>);

#[derive(Clone, Serialize)]
struct Status {
    key: &'static str,
    presses: u32,
    visible: bool,
    permission: &'static str,
    frontmost: String,
    in_poe: bool,
}

fn permission() -> &'static str {
    #[cfg(target_os = "macos")]
    return macos::listen_permission();
    #[cfg(not(target_os = "macos"))]
    return "not needed";
}

#[tauri::command]
fn check_prices(app: AppHandle) {
    core::check_prices(&shell(&app));
}

// The view commands run `async`: off the main thread, which drives every window, since
// building a view takes a few milliseconds under the state lock.
#[tauri::command(async)]
fn gems_view(state: State<'_, AppState>) -> Option<core::GemsView> {
    core::gems_view_of(&state.locked())
}

/// The Gems section opened: import again if the last import is over a minute old.
#[tauri::command]
fn refresh_gems(app: AppHandle) {
    core::import_gems(&shell(&app), false);
}

/// The player's Skill set pick; None follows the Tree spec again.
#[tauri::command]
fn set_skill_set(skill_set: Option<usize>, app: AppHandle) -> Result<(), String> {
    core::set_skill_set(&shell(&app), skill_set)
}

#[tauri::command(async)]
fn items_view(state: State<'_, AppState>) -> Option<core::ItemsView> {
    core::items_view_of(&state.locked())
}

/// The Items section opened: without a Character's league, learn this season's once, for Trade links.
#[tauri::command]
fn refresh_items(app: AppHandle) {
    core::refresh_items(&shell(&app));
}

/// The player's Item set pick; None follows the Tree spec again.
#[tauri::command]
fn set_item_set(item_set: Option<usize>, app: AppHandle) -> Result<(), String> {
    core::set_item_set(&shell(&app), item_set)
}

fn place_in_corner(win: &WebviewWindow) {
    let Ok(Some(monitor)) = win.current_monitor() else { return };
    let Ok(size) = win.outer_size() else { return };
    let area = monitor.work_area();
    let margin = 16;
    let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
    let y = area.position.y + margin;
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// The game frame in logical pixels, for the panel window's scale.
fn logical_frame(win: &WebviewWindow, frame: gamewin::Frame) -> gamewin::Frame {
    let scale = if gamewin::LOGICAL { 1.0 } else { win.scale_factor().unwrap_or(1.0) };
    gamewin::Frame { x: frame.x / scale, y: frame.y / scale, w: frame.w / scale, h: frame.h / scale }
}

fn logical_size(win: &WebviewWindow) -> (f64, f64) {
    let scale = win.scale_factor().unwrap_or(1.0);
    win.outer_size().map_or((436.0, 520.0), |s| (s.width as f64 / scale, s.height as f64 / scale))
}

/// The Gem panel's window; the Corner panel's is "corner".
const GEM_PANEL: &str = "gempanel";
/// The Guide panel's window.
const GUIDE_PANEL: &str = "guidepanel";

/// The panel window a page names: "gems" is the Gem panel, "guide" the Guide panel,
/// anything else the Corner panel.
fn panel_label(which: Option<&str>) -> &'static str {
    match which {
        Some("gems") => GEM_PANEL,
        Some("guide") => GUIDE_PANEL,
        _ => "corner",
    }
}

/// Puts a panel inside the game window at the player's spot (by default the Corner panel
/// top-right, the Gem panel beside the gem level-up icons, the Guide panel above the skill
/// bar), or in the screen corner when the game window can't be found.
fn position_panel(app: &AppHandle, win: &WebviewWindow) {
    let label = win.label();
    let (frame, spot, dragging) = {
        let st = app.state::<AppState>();
        let st = st.locked();
        let spot = match label {
            GEM_PANEL => st.saved.gem_spot,
            GUIDE_PANEL => st.saved.guide_spot,
            _ => st.saved.panel_spot,
        };
        (st.frame, spot, st.drag_from.is_some())
    };
    if dragging {
        return;
    }
    let Some(frame) = frame else { return place_in_corner(win) };
    let (frame, size) = (logical_frame(win, frame), logical_size(win));
    let (x, y) = match (spot, label) {
        (None, GEM_PANEL) => placement::beside_gem_icons(frame, size),
        (None, GUIDE_PANEL) => placement::above_skill_bar(frame, size),
        _ => placement::place(frame, size, spot),
    };
    let _ = win.set_position(LogicalPosition::new(x, y));
}

/// Clicking the panel mustn't take focus from the game.
#[cfg(target_os = "windows")]
fn no_activate(win: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
    let Ok(hwnd) = win.hwnd() else { return };
    unsafe {
        let hwnd = hwnd.0 as _;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_NOACTIVATE as isize);
    }
}

fn show(win: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    macos::order_front(win);
    #[cfg(not(target_os = "macos"))]
    let _ = win.show();
}

fn hide(win: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    macos::order_out(win);
    #[cfg(not(target_os = "macos"))]
    let _ = win.hide();
}

/// The window `label`, made from its tauri.conf.json entry if it doesn't exist. No window
/// exists at launch: each one is a whole web renderer (~70 MB), so a panel is made when it
/// first shows and the Main window when it opens.
fn window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    if let Some(win) = app.get_webview_window(label) {
        return Some(win);
    }
    let config = app.config().app.windows.iter().find(|w| w.label == label)?;
    let win = tauri::WebviewWindowBuilder::from_config(app, config).ok()?.build().ok()?;
    if label == "main" {
        // closing it destroys it; the tray makes it again
        let handle = app.clone();
        win.on_window_event(move |e| {
            if let tauri::WindowEvent::Destroyed = e {
                MAIN_QUEUE.locked().0 = false;
                // an editor left open closes with it, as if closed without saving
                if let Some(st) = handle.try_state::<AppState>() {
                    let mut st = st.locked();
                    st.pending = None;
                    st.editor_epoch = None;
                }
                #[cfg(target_os = "macos")]
                macos::set_dock_icon(false);
            }
        });
    } else {
        place_in_corner(&win);
        // the panels take the mouse (scroll to zoom, drag to move) but never focus,
        // so the game keeps the keyboard
        #[cfg(target_os = "macos")]
        {
            macos::make_nonactivating(&win);
            macos::float_over_fullscreen(&win);
        }
        #[cfg(target_os = "windows")]
        no_activate(&win);
    }
    Some(win)
}

/// How long a hidden panel keeps its window, so toggling it back is instant. After that the
/// window is destroyed, freeing its renderer, and made again when the panel next shows.
const PANEL_KEEP: Duration = Duration::from_secs(30);

/// Bumped each time a panel shows or hides: a destroy scheduled on hiding goes ahead only
/// if the panel hasn't shown or hidden since.
static PANEL_EPOCHS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

fn panel_epoch(label: &str) -> &'static AtomicU64 {
    &PANEL_EPOCHS[match label {
        GEM_PANEL => 1,
        GUIDE_PANEL => 2,
        _ => 0,
    }]
}

fn show_panel(app: &AppHandle, label: &'static str) {
    panel_epoch(label).fetch_add(1, Ordering::SeqCst);
    let Some(win) = window(app, label) else { return };
    position_panel(app, &win);
    show(&win);
}

fn hide_panel(app: &AppHandle, label: &'static str) {
    let Some(win) = app.get_webview_window(label) else { return };
    if !win.is_visible().unwrap_or(false) {
        return;
    }
    hide(&win);
    let epoch = panel_epoch(label).fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PANEL_KEEP);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if panel_epoch(label).load(Ordering::SeqCst) != epoch {
                return;
            }
            if let Some(win) = handle.get_webview_window(label).filter(|w| !w.is_visible().unwrap_or(true)) {
                // back to its own class first, or WebKit's teardown throws (see macos::restore_class)
                #[cfg(target_os = "macos")]
                macos::restore_class(&win);
                let _ = win.destroy();
            }
        });
    });
}

/// Whether the Main window has loaded (it calls `main_ready`), and what was sent to it
/// before then: the latest of each event, handed over once it has.
static MAIN_QUEUE: Mutex<(bool, Vec<(&'static str, serde_json::Value)>)> = Mutex::new((false, Vec::new()));

/// Sends `event` to the Main window, or keeps it until the window has loaded: it's made on
/// opening and destroyed on closing, so it may not exist yet.
fn emit_main<S: Serialize + Clone>(app: &AppHandle, event: &'static str, payload: S) {
    let mut queue = MAIN_QUEUE.locked();
    if queue.0 {
        drop(queue);
        let _ = app.emit_to("main", event, payload);
        return;
    }
    let Ok(value) = serde_json::to_value(payload) else { return };
    queue.1.retain(|(e, _)| *e != event);
    queue.1.push((event, value));
}

/// The Main window has loaded: it takes what was sent to it before, and hears the rest live.
#[tauri::command]
fn main_ready() -> Vec<(&'static str, serde_json::Value)> {
    let mut queue = MAIN_QUEUE.locked();
    queue.0 = true;
    std::mem::take(&mut queue.1)
}

fn run_toggle_loop(app: AppHandle, rx: mpsc::Receiver<Msg>) {
    let mut presses = 0;
    // never shown outside the game, so not at launch either: the tray icon says it's running
    let mut visible = false;
    let mut gems_visible = false;
    let mut guide_visible = false;
    let mut frontmost = foreground::frontmost_app();
    let mut key = "none yet";
    for msg in rx {
        let mut in_poe = foreground::is_poe(&frontmost);
        // the frontmost app is polled twice a second: a hotkey pressed just after switching
        // to the game asks again rather than being dropped
        if !in_poe && matches!(msg, Msg::Hotkey | Msg::GemHotkey | Msg::GuideHotkey) {
            frontmost = foreground::frontmost_app();
            in_poe = foreground::is_poe(&frontmost);
        }
        match msg {
            // showing needs the game in front; hiding works from anywhere
            Msg::Hotkey if in_poe || visible => {
                presses += 1;
                key = "panel hotkey";
                visible = !visible;
            }
            Msg::GemHotkey if in_poe || gems_visible => {
                key = "gem panel hotkey";
                gems_visible = !gems_visible;
                // opening it brings the gems up to date, at most once a minute
                if gems_visible {
                    core::import_gems(&shell(&app), false);
                }
            }
            Msg::GuideHotkey if in_poe || guide_visible => {
                key = "guide panel hotkey";
                guide_visible = !guide_visible;
            }
            Msg::Zoom(step) if visible => {
                let _ = app.emit_to("corner", "zoom", step);
                continue;
            }
            Msg::Pan(dx, dy) if visible => {
                let _ = app.emit_to("corner", "pan", (dx, dy));
                continue;
            }
            Msg::Frontmost(name, frame) => {
                let shown = visible || gems_visible || guide_visible;
                let moved = {
                    let st = app.state::<AppState>();
                    let mut st = st.locked();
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
                if name == frontmost && !(moved && shown) {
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
            Msg::Rebind(binds) => keys::rebind(&app, *binds),
            _ => continue,
        }
        let shown = visible || gems_visible || guide_visible;
        PANELS_SHOWN.store(shown, Ordering::Relaxed);
        // a panel opening needs the game window now, not at the next poll
        if shown && foreground::is_poe(&frontmost) {
            let st = app.state::<AppState>();
            let missing = st.locked().frame.is_none();
            if missing {
                let frame = gamewin::frontmost_frame();
                st.locked().frame = frame;
            }
        }
        // take the binds from the game only while it's in front (zoom and pan only with the panel shown)
        let want = if foreground::is_poe(&frontmost) { keys::TOGGLE | if visible { keys::VIEW } else { 0 } } else { 0 };
        keys::grab(&app, want);
        let status = Status {
            key,
            presses,
            visible,
            permission: permission(),
            in_poe: foreground::is_poe(&frontmost),
            frontmost: frontmost.clone(),
        };
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            for (label, shown) in [(GEM_PANEL, gems_visible), (GUIDE_PANEL, guide_visible), ("corner", status.visible)] {
                if shown {
                    show_panel(&handle, label)
                } else {
                    hide_panel(&handle, label)
                }
            }
            // the Corner panel and the Main window's permission banner
            let _ = handle.emit("status", status);
        });
    }
}

/// Whether any in-game panel shows: only then does the poll look for the game window.
static PANELS_SHOWN: AtomicBool = AtomicBool::new(false);

fn poll_frontmost(tx: mpsc::Sender<Msg>) {
    loop {
        let app = foreground::frontmost_app();
        let frame = if PANELS_SHOWN.load(Ordering::Relaxed) && foreground::is_poe(&app) { gamewin::frontmost_frame() } else { None };
        if tx.send(Msg::Frontmost(app, frame)).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[tauri::command]
async fn load_build(input: String, app: AppHandle) -> Result<core::Loaded, String> {
    let shell = shell(&app);
    tauri::async_runtime::spawn_blocking(move || core::load_build(&shell, input)).await.map_err(|e| e.to_string())?
}

/// The spec's points in the order the panel will suggest them.
#[tauri::command(async)]
fn spec_order(spec: usize, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    core::spec_order(&state.locked(), spec)
}

#[tauri::command(async)]
fn current_setup(state: State<'_, AppState>) -> core::Setup {
    core::current_setup_of(&state.locked())
}

#[tauri::command]
fn key_binds(state: State<'_, AppState>) -> poe_tracker_core::keys::Binds {
    state.locked().saved.binds.clone()
}

/// Saves new key binds and listens for them at once; None puts back the defaults.
#[tauri::command]
fn set_binds(binds: Option<poe_tracker_core::keys::Binds>, app: AppHandle) -> Result<poe_tracker_core::keys::Binds, String> {
    core::set_binds(&shell(&app), binds)
}

/// Lets the player pick Client.txt when it isn't in a usual install folder.
#[tauri::command]
async fn choose_log(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().set_title(i18n::tr("msg.findLog", &[])).blocking_pick_file();
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    core::set_log_path(&shell(&app), path).map(Some)
}

/// Lists the account's characters for the Build section.
#[tauri::command]
async fn find_characters(account: String) -> Result<Vec<poeapi::Character>, String> {
    tauri::async_runtime::spawn_blocking(move || poeapi::characters(&account)).await.map_err(|e| e.to_string())?
}

/// Saves the setup. With `taken` the Seed is the first points in order (and the first
/// `asc_taken` Ascendancy points); without, it's imported from pathofexile.com.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn save_setup(
    name: String,
    create: bool,
    keep: bool,
    spec: usize,
    account: String,
    character: String,
    taken: Option<usize>,
    asc_taken: Option<usize>,
    app: AppHandle,
) -> Result<(), String> {
    let form = core::SaveSetup { name, create, keep, spec, account, character, taken, asc_taken };
    let shell = shell(&app);
    tauri::async_runtime::spawn_blocking(move || core::save_setup(&shell, form)).await.map_err(|e| e.to_string())?
}

/// How many Next points the panel numbers: saved as soon as the player changes it.
#[tauri::command]
fn set_points(points: usize, app: AppHandle) -> Result<usize, String> {
    core::set_points(&shell(&app), points)
}

/// The Settings Run timer switch.
#[tauri::command]
fn set_run_timer(on: bool, app: AppHandle) -> Result<bool, String> {
    core::set_run_timer(&shell(&app), on)
}

/// Every page's strings in the current Language, and the choices for the Settings picker.
#[tauri::command]
fn i18n(state: State<'_, AppState>) -> i18n::Strings {
    i18n::strings(state.locked().saved.language.clone())
}

/// The Settings Language picker: a language's tag, or None to follow the system.
#[tauri::command]
fn set_language(language: Option<String>, app: AppHandle) -> Result<String, String> {
    core::set_language(&shell(&app), language)
}

/// The Main window's Re-sync character button.
#[tauri::command]
fn resync_character(app: AppHandle) {
    core::resync(&shell(&app));
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    /// a downloaded update, waiting for a restart
    update: Option<String>,
    /// a newer version the player can update to now
    available: Option<String>,
}

#[tauri::command]
fn app_info(app: AppHandle, state: State<'_, AppState>) -> AppInfo {
    let st = state.locked();
    AppInfo {
        version: app.package_info().version.to_string(),
        update: st.update_ready.clone(),
        available: st.update_offer.clone(),
    }
}


/// What's new since the version the player last ran; empty once they've closed it.
#[tauri::command]
fn whats_new(state: State<'_, AppState>) -> Vec<changelog::Entry> {
    core::whats_new(&state.locked())
}

/// The player closed the What's new pop-up: it won't show again until the next version.
#[tauri::command]
fn whats_new_seen(app: AppHandle) -> Result<(), String> {
    core::whats_new_seen(&shell(&app), &app.package_info().version.to_string())
}

/// The player asked to update now: download and install the offered version, then restart
/// into it. (On Windows the installer closes the app itself.)
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app.state::<Offer>().0.locked().clone().ok_or_else(|| i18n::tr("msg.noUpdate", &[]))?;
    let _ = app.emit("update_progress", &update.version);
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| i18n::tr("msg.updateFailed", &[("error", &e)]))?;
    app.restart();
}

#[tauri::command]
fn restart_to_update(app: AppHandle) {
    app.restart();
}

/// Opens a Trade link or a page of Cyclon's guide in the player's browser.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    core::open_link(&url)
}

/// Opens System Settings at Input Monitoring, where the player allows the key hook.
#[tauri::command]
fn open_input_monitoring() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
/// Shrinks the corner window to the panel, so the empty space under it doesn't
/// catch clicks meant for the game.
#[tauri::command]
fn fit_panel(height: f64, which: Option<String>, app: AppHandle) {
    let Some(win) = app.get_webview_window(panel_label(which.as_deref())) else { return };
    let Ok(scale) = win.scale_factor() else { return };
    let Ok(size) = win.outer_size() else { return };
    let width = size.width as f64 / scale;
    let _ = win.set_size(tauri::LogicalSize::new(width, height.clamp(80.0, 900.0)));
    // a panel near the bottom of the game window has to stay inside it
    position_panel(&app, &win);
}

/// The player dragging the Corner panel by its title: `dx`, `dy` are logical pixels
/// since the drag started. Dropping it remembers the spot within the game window.
#[tauri::command]
fn drag_panel(
    phase: String,
    dx: f64,
    dy: f64,
    which: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let label = panel_label(which.as_deref());
    let Some(win) = app.get_webview_window(panel_label(which.as_deref())) else { return Ok(()) };
    // window queries first, so the app state is never locked while waiting on the window
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    let pos = win.outer_position().map_err(|e| e.to_string())?;
    let size = logical_size(&win);
    let mut st = state.locked();
    if phase == "start" {
        st.drag_from = Some((pos.x as f64 / scale, pos.y as f64 / scale));
        return Ok(());
    }
    let Some(from) = st.drag_from else { return Ok(()) };
    let mut at = (from.0 + dx, from.1 + dy);
    let frame = st.frame.map(|f| {
        let s = if gamewin::LOGICAL { 1.0 } else { scale };
        gamewin::Frame { x: f.x / s, y: f.y / s, w: f.w / s, h: f.h / s }
    });
    if let Some(frame) = frame {
        at = placement::place(frame, size, Some(placement::spot_of(frame, size, at)));
    }
    if phase == "end" {
        st.drag_from = None;
        if let Some(frame) = frame {
            let spot = Some(placement::spot_of(frame, size, at));
            match label {
                GEM_PANEL => st.saved.gem_spot = spot,
                GUIDE_PANEL => st.saved.guide_spot = spot,
                _ => st.saved.panel_spot = spot,
            }
            store::save(&st.path, &st.saved)?;
        }
    }
    drop(st);
    let _ = win.set_position(LogicalPosition::new(at.0, at.1));
    Ok(())
}

#[tauri::command(async)]
/// `current`: only the current step, for the Guide panel, which shows nothing else. The
/// whole campaign is ~125 KB of JSON, sent again on every area change.
fn guide_view(current: Option<bool>, state: State<'_, AppState>) -> core::GuideView {
    core::guide_view_of(&state.locked(), current == Some(true))
}

/// Puts a gem name on the clipboard for the game's search. Done here because the Guide
/// panel never takes focus, and a page without focus can't write the clipboard.
#[tauri::command]
fn copy_text(text: String, app: AppHandle) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// The player moving the guide by hand: the Guide panel's ‹ › or a click in the Guide section.
#[tauri::command]
fn guide_jump(step: usize, app: AppHandle) -> Result<(), String> {
    core::guide_jump(&shell(&app), step)
}

/// New route switches; the guide keeps its place.
#[tauri::command]
fn guide_options(options: guide::Options, app: AppHandle) -> Result<(), String> {
    core::guide_options(&shell(&app), options)
}

/// Starts the Character's run timer over: it begins again at the next area change.
#[tauri::command]
fn guide_timer_reset(app: AppHandle) -> Result<(), String> {
    core::guide_timer_reset(&shell(&app))
}

#[tauri::command(async)]
fn panel_view(state: State<'_, AppState>) -> Option<tree::PanelView> {
    core::panel_view_of(&state.locked())
}

#[tauri::command(async)]
fn build_view(state: State<'_, AppState>) -> Option<core::BuildView> {
    core::build_view_of(&state.locked())
}

/// Switches the current Tree spec; the Allocated nodes carry over.
#[tauri::command]
fn set_spec(spec: usize, app: AppHandle) -> Result<(), String> {
    core::set_spec(&shell(&app), spec)
}

#[tauri::command]
fn loadouts(state: State<'_, AppState>) -> Vec<store::LoadoutEntry> {
    state.locked().saved.loadout_list()
}

/// Opens the Build section's editor: "new", "copy" or "edit" Loadout `index`.
#[tauri::command]
fn open_editor(mode: String, index: usize, app: AppHandle) -> Result<core::Setup, String> {
    core::open_editor(&shell(&app), &mode, index)
}

/// The editor closed without saving: forget the build loaded in it.
#[tauri::command]
fn close_editor(state: State<'_, AppState>) {
    core::close_editor(&mut state.locked());
}

#[tauri::command]
fn switch_loadout(index: usize, app: AppHandle) -> Result<(), String> {
    core::switch_loadout(&shell(&app), index)
}

#[tauri::command]
fn delete_loadout(index: usize, app: AppHandle) -> Result<(), String> {
    core::delete_loadout(&shell(&app), index)
}

/// Shows the Main window, at `section` ("tree", "gems", "guide", "build" or "settings") when given;
/// otherwise the page picks (Build until a build is saved, then the last section used).
fn open_main(app: &AppHandle, section: Option<&'static str>) {
    let Some(win) = window(app, "main") else { return };
    #[cfg(target_os = "macos")]
    {
        macos::set_dock_icon(true);
        macos::activate();
    }
    if let Some(section) = section {
        emit_main(app, "section", section);
    }
    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_focus();
}

/// The test-build update feed: CI's rolling `test-builds` release, whose latest.json always
/// names the newest build, test prerelease or full release.
const TEST_FEED: &str = "https://github.com/rodgons/poe-tracker/releases/download/test-builds/latest.json";

/// The updater for this machine: the full releases everyone gets, or the test-build feed when
/// the owner has put an empty `test-builds` file in the app's config folder (there is no switch
/// in the app, so players never land on a test build by accident).
fn updater_for(app: &AppHandle) -> tauri_plugin_updater::Result<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;
    let wants_tests = app.path().app_config_dir().is_ok_and(|dir| dir.join("test-builds").exists());
    if !wants_tests {
        return app.updater();
    }
    let feed = tauri::Url::parse(TEST_FEED).expect("test feed URL");
    app.updater_builder().endpoints(vec![feed])?.build()
}

/// How often the running app looks for a newer version.
const UPDATE_EVERY: Duration = Duration::from_secs(30 * 60);

/// Auto-update. At launch: if GitHub has a newer release, download and install it, then restart
/// into it straight away unless a panel is showing; then the sidebar and the tray offer the
/// restart instead, so an update never takes a panel away mid-game. (On Windows the installer
/// closes the app itself.) After that, every half hour: a newer version is only offered (sidebar
/// button, tray item), and downloaded when the player asks. Any failure leaves this version running.
async fn update(app: AppHandle, menu: Menu<tauri::Wry>) {
    let updater = match updater_for(&app) {
        Ok(updater) => updater,
        Err(e) => return eprintln!("updater unavailable: {e}"),
    };
    match updater.check().await {
        Ok(Some(update)) => match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => return downloaded(&app, &menu, &update.version),
            Err(e) => eprintln!("update to {} failed: {e}", update.version),
        },
        Ok(None) => {}
        Err(e) => eprintln!("update check failed: {e}"),
    }
    let mut item: Option<MenuItem<tauri::Wry>> = None;
    loop {
        let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(UPDATE_EVERY)).await;
        let update = match updater.check().await {
            Ok(Some(update)) => update,
            Ok(None) => continue,
            Err(e) => {
                eprintln!("update check failed: {e}");
                continue;
            }
        };
        let version = update.version.clone();
        {
            let st = app.state::<AppState>();
            let mut st = st.locked();
            if st.update_offer.as_ref().is_some_and(|v| *v == version) {
                continue;
            }
            st.update_offer = Some(version.clone());
            *app.state::<Offer>().0.locked() = Some(update);
        }
        let _ = app.emit("update_available", &version);
        let label = i18n::tr("tray.updateNow", &[("version", &version)]);
        match &item {
            Some(i) => {
                let _ = i.set_text(label);
            }
            None => match MenuItem::with_id(&app, "update_now", label, true, None::<&str>) {
                Ok(i) => {
                    let _ = menu.insert(&i, 0);
                    item = Some(i);
                }
                Err(e) => eprintln!("update menu item: {e}"),
            },
        }
    }
}

/// The tray menu, kept so its items can take a new Language.
struct Tray(Menu<tauri::Wry>);

/// Puts the tray menu's items in the current Language.
fn translate_tray(app: &AppHandle) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let (ready, offer) = match app.try_state::<AppState>() {
        Some(st) => {
            let st = st.locked();
            (st.update_ready.clone(), st.update_offer.clone())
        }
        None => (None, None),
    };
    let mut items: Vec<(&str, String)> =
        vec![("open", i18n::tr("tray.open", &[])), ("settings", i18n::tr("tray.settings", &[])), ("quit", i18n::tr("tray.quit", &[]))];
    if let Some(v) = ready {
        items.push(("update", i18n::tr("tray.restartToUpdate", &[("version", &v)])));
    }
    if let Some(v) = offer {
        items.push(("update_now", i18n::tr("tray.updateNow", &[("version", &v)])));
    }
    for (id, text) in items {
        if let Some(item) = tray.0.get(id).as_ref().and_then(|i| i.as_menuitem()) {
            let _ = item.set_text(text);
        }
    }
}

/// An update installed at launch: restart into it now, or offer the restart while a panel shows.
fn downloaded(app: &AppHandle, menu: &Menu<tauri::Wry>, version: &str) {
    let panel_shown = ["corner", GEM_PANEL, GUIDE_PANEL]
        .iter()
        .any(|l| app.get_webview_window(l).and_then(|w| w.is_visible().ok()).unwrap_or(false));
    if !panel_shown {
        app.restart();
    }
    if let Some(st) = app.try_state::<AppState>() {
        st.locked().update_ready = Some(version.to_string());
    }
    let _ = app.emit_to("main", "update_ready", version);
    let label = i18n::tr("tray.restartToUpdate", &[("version", &version)]);
    match MenuItem::with_id(app, "update", label, true, None::<&str>) {
        Ok(item) => {
            let _ = menu.insert(&item, 0);
        }
        Err(e) => eprintln!("update menu item: {e}"),
    }
}

#[tauri::command]
fn initial_status() -> Status {
    let frontmost = foreground::frontmost_app();
    Status {
        key: "none yet",
        presses: 0,
        visible: true,
        permission: permission(),
        in_poe: foreground::is_poe(&frontmost),
        frontmost,
    }
}

pub fn run() {
    // On a Wayland session, run under XWayland so the window can sit on top
    // and the X11 key hook sees keys going to the game (an X11 client).
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        // the Main window's size and position; never whether it's showing, and never the panel
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_denylist(&["corner"])
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        return;
                    }
                    if let (Some(msg), Some(tx)) = (keys::grabbed_message(shortcut), app.try_state::<KeyTx>()) {
                        let _ = tx.0.locked().send(msg);
                    }
                })
                .build(),
        )
        // checked from Rust at launch (see `update`); no capability lets a page call it
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            main_ready,
            initial_status,
            load_build,
            spec_order,
            current_setup,
            key_binds,
            set_binds,
            save_setup,
            panel_view,
            choose_log,
            find_characters,
            fit_panel,
            drag_panel,
            build_view,
            set_spec,
            set_points,
            i18n,
            set_language,
            resync_character,
            gems_view,
            refresh_gems,
            set_skill_set,
            items_view,
            refresh_items,
            check_prices,
            set_item_set,
            open_link,
            guide_view,
            guide_timer_reset,
            set_run_timer,
            guide_jump,
            loadouts,
            switch_loadout,
            delete_loadout,
            open_editor,
            close_editor,
            guide_options,
            copy_text,
            app_info,
            restart_to_update,
            whats_new,
            whats_new_seen,
            install_update,
            open_input_monitoring
        ])
        .setup(|app| {
            let path = store::path(app.path().app_config_dir()?);
            let state = core::launch(path, &app.package_info().version.to_string());
            let first_run = state.saved.build.is_none();
            let show_whats_new = !state.whats_new.is_empty();
            app.manage(Mutex::new(state));
            app.manage(Offer(Mutex::new(None)));
            core::upgrade_build(shell(app.handle()));

            // opening the app opens the Main window, as any app does; it stays in the tray after
            // closing. Not over the game, though: a restart to update mid-game stays out of the way,
            // unless there's something to tell (first run, What's new, a missing permission).
            let open_at_launch = first_run || show_whats_new || permission().contains("NOT") || !foreground::is_poe(&foreground::frontmost_app());

            #[cfg(target_os = "macos")]
            {
                // the app starts as a regular one (Dock icon). Hiding the icon only to show it again
                // a moment later for the Main window leaves no icon at all: macOS makes the switch
                // asynchronously, and a quick hide then show loses the show. So decide once here.
                if !open_at_launch {
                    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                }
                macos::request_listen_permission();
            }

            let (tx, rx) = mpsc::channel();
            app.manage(KeyTx(Mutex::new(tx.clone())));
            let open_item = MenuItem::with_id(app, "open", i18n::tr("tray.open", &[]), true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", i18n::tr("tray.settings", &[]), true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", i18n::tr("tray.quit", &[]), true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &settings_item, &separator, &quit])?;
            app.manage(Tray(menu.clone()));
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("POE Tracker")
                .menu(&menu)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "open" => open_main(app, None),
                    "settings" => open_main(app, Some("settings")),
                    "update" => app.restart(),
                    "update_now" => {
                        let h = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = install_update(h.clone()).await {
                                let _ = h.emit("update_error", e);
                            }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            if open_at_launch {
                open_main(app.handle(), None);
            }

            keys::spawn(tx.clone());
            std::thread::spawn(move || poll_frontmost(tx));
            let handle = app.handle().clone();
            std::thread::spawn(move || run_toggle_loop(handle, rx));
            let handle = app.handle().clone();
            std::thread::spawn(move || core::follow_log(Shell(handle)));
            tauri::async_runtime::spawn(update(app.handle().clone(), menu));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building POE Tracker")
        .run(|#[allow(unused_variables)] app, event| match event {
            // the app lives in the tray: closing its last window (code None) isn't quitting
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            // macOS: opening the app again while it runs (Finder, Launchpad, Spotlight, the Dock)
            // opens the Main window
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => open_main(app, None),
            _ => {}
        });
}
