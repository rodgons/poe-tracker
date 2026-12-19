// A corner panel showing the next passive points of a Path of Building tree spec,
// toggled by the panel hotkey (Alt/Option+P) while Path of Exile is frontmost,
// via a listen-only key hook. Nothing here ever sends input to the game.
use locks::Locked;
use serde::Serialize;
use std::{
    collections::HashSet,
    path::PathBuf,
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

mod changelog;
mod clientlog;
mod foreground;
mod gamewin;
mod gems;
mod guide;
mod i18n;
mod items;
mod keys;
mod locks;
#[cfg(target_os = "macos")]
mod macos;
mod placement;
mod pob;
mod poeapi;
mod prices;
#[cfg(feature = "bench")]
#[doc(hidden)]
pub mod bench;
mod store;
mod tree;

struct App {
    path: PathBuf,
    saved: store::Saved,
    /// a build loaded in the Build section but not saved yet, with what was pasted
    pending: Option<(String, pob::Build)>,
    /// the Client.txt being followed, if one was found
    watching: Option<PathBuf>,
    /// the character the last level-up line named
    playing: Option<String>,
    /// what the last Re-sync did, shown until the next tick
    synced: Option<String>,
    /// the game window's frame while PoE is frontmost
    frame: Option<gamewin::Frame>,
    /// where the Corner panel was (logical) when the player started dragging it
    drag_from: Option<(f64, f64)>,
    /// nodes clicked for refund in the game. The log says nothing on Apply or Cancel,
    /// so they stay Allocated until an import on the next area change settles them.
    refunding: Vec<u32>,
    /// that import failed (or there's no account): wait for a Re-sync instead
    refund_unchecked: bool,
    /// the `epoch` a refund-settling import is running for, so area changes don't stack them
    refund_job: Option<u64>,
    /// bumps whenever the active Loadout, its Character or its Tree spec changes, so an import
    /// that started before lands nowhere instead of on the wrong Loadout
    epoch: u64,
    /// the `epoch` the Build section's editor opened at: a Save after the game log switched
    /// Loadouts under it would write the draft onto the other one
    editor_epoch: Option<u64>,
    /// numbers each gems import, so only the latest one clears `gems.busy`
    gems_job: u64,
    /// a downloaded update's version, waiting for a restart
    update_ready: Option<String>,
    /// a newer version found while the app runs, not downloaded until the player asks
    update_offer: Option<tauri_plugin_updater::Update>,
    /// what's new since the version the player last ran, until they close the pop-up
    whats_new: Vec<changelog::Entry>,
    /// the Character's socketed gems from the last items import
    gems: Gems,
    /// the area the player is in and its level, from the log
    area: Option<(String, u32)>,
    /// this season's softcore league, for Trade links before a Character's league is known
    season_league: Option<String>,
    /// that league is being learned or known; a failed lookup clears it to try again
    season_tried: bool,
    /// seconds since 1970 when the log last moved the run timer (this session only)
    timer_wall: Option<u64>,
    /// poe.ninja prices, fetched when the player presses Check prices
    prices: Prices,
    /// what the log changed while it hadn't said who is playing, so it can be undone when
    /// that turns out to be another Character
    unconfirmed: Option<Unconfirmed>,
}

/// The followed Character as it was when the log began changing it without having named who
/// is playing (the game or the app just started), and the lines that changed it since. A
/// level-up line settles it: the followed Character's keeps the changes; another's undoes
/// them and, when that Character has a Loadout, plays the lines again there.
struct Unconfirmed {
    /// the `epoch` it was taken at: once the player changes Loadout or spec it no longer applies
    epoch: u64,
    allocated: Vec<u32>,
    refunding: Vec<u32>,
    /// the Character's Leveling guide progress; None when it had none
    guide: Option<store::GuideProgress>,
    best_acts: Vec<Option<u64>>,
    lines: Vec<String>,
    /// a passive changed since the profile last said what the followed Character's tree holds
    passives: bool,
}

/// The most lines kept for replaying on another Character: a long session's worth.
const UNCONFIRMED_LINES: usize = 5000;

/// The last price check, for the league Trade links search.
#[derive(Default)]
struct Prices {
    table: Option<prices::Table>,
    busy: bool,
    /// the league of the last check, and why it failed
    error: Option<(String, String)>,
}

/// What the Items and Gems sections show about prices.
#[derive(Serialize)]
struct PricesView {
    /// SSF and no league known yet have none
    can: bool,
    busy: bool,
    /// seconds since 1970 of the prices shown; None before a check for this league
    at: Option<u64>,
    /// chaos per divine
    divine: Option<f64>,
    error: Option<String>,
    /// fewer listings than this and a price is a guess
    few: u32,
}

/// Checks again at most this often: poe.ninja updates its prices about hourly.
const PRICES_EVERY: u64 = 5 * 60;

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The last items import from pathofexile.com, and when it can run again.
#[derive(Default)]
struct Gems {
    owned: Option<Vec<poeapi::OwnedGem>>,
    /// fire, cold, lightning, chaos from the worn gear, as of `at`
    resists: Option<[i32; 4]>,
    /// seconds since 1970 when `owned` was imported
    at: Option<u64>,
    /// why the last import failed
    error: Option<String>,
    busy: bool,
    tried: Option<std::time::Instant>,
}

/// Imports at most this often, unless the player asked (Save, Re-sync): get-items allows
/// 90 requests per 30 minutes per IP.
const GEMS_EVERY: Duration = Duration::from_secs(60);

impl App {
    fn new(path: PathBuf, saved: store::Saved, whats_new: Vec<changelog::Entry>) -> App {
        App {
            path,
            saved,
            pending: None,
            watching: None,
            playing: None,
            synced: None,
            frame: None,
            drag_from: None,
            refunding: Vec::new(),
            refund_unchecked: false,
            refund_job: None,
            epoch: 0,
            editor_epoch: None,
            gems_job: 0,
            update_ready: None,
            update_offer: None,
            whats_new,
            gems: Gems::default(),
            area: None,
            season_league: None,
            season_tried: false,
            timer_wall: None,
            prices: Prices::default(),
            unconfirmed: None,
        }
    }

    /// Before a line changes the followed Character while nobody is known to be playing:
    /// remember how it was (once), and the line.
    fn note_unconfirmed(&mut self, line: &str, passive: bool) {
        if self.playing.is_some() {
            return;
        }
        if self.unconfirmed.as_ref().is_some_and(|u| u.epoch != self.epoch) {
            self.unconfirmed = None;
        }
        if self.unconfirmed.is_none() {
            let s = &self.saved;
            self.unconfirmed = Some(Unconfirmed {
                epoch: self.epoch,
                allocated: s.allocated.clone(),
                refunding: self.refunding.clone(),
                guide: s.guide.get(&s.character.to_lowercase()).cloned(),
                best_acts: s.best_acts.clone(),
                lines: Vec::new(),
                passives: false,
            });
        }
        if let Some(u) = self.unconfirmed.as_mut() {
            if u.lines.len() < UNCONFIRMED_LINES {
                u.lines.push(line.to_string());
            }
            u.passives |= passive;
        }
    }

    /// The log named another Character: put the followed one back as it was before the
    /// unconfirmed lines. Returns those lines, for that other Character.
    fn undo_unconfirmed(&mut self) -> Option<Vec<String>> {
        let u = self.unconfirmed.take().filter(|u| u.epoch == self.epoch)?;
        let s = &mut self.saved;
        s.allocated = u.allocated;
        let key = s.character.to_lowercase();
        match u.guide {
            Some(g) => drop(s.guide.insert(key, g)),
            None => drop(s.guide.remove(&key)),
        }
        s.best_acts = u.best_acts;
        self.refunding = u.refunding;
        self.timer_wall = None;
        Some(u.lines)
    }

    /// Ticking pauses while the log shows a different character playing.
    fn paused_for(&self) -> Option<&str> {
        let playing = self.playing.as_deref()?;
        let chosen = self.saved.character.as_str();
        (!chosen.is_empty() && !playing.eq_ignore_ascii_case(chosen)).then_some(playing)
    }

    /// A picked file that's gone (game moved, drive unplugged) counts as not found,
    /// so the log follower waits for it instead of spinning.
    fn log_path(&self) -> Option<PathBuf> {
        self.saved.log_path.clone().or_else(clientlog::find).filter(|p| p.is_file())
    }
}

type AppState = Mutex<App>;

#[derive(Serialize)]
struct SpecChoice {
    title: String,
    points: usize,
    /// the spec's Ascendancy and its point count; None when it has none
    ascendancy: Option<String>,
    asc_points: usize,
}

#[derive(Serialize)]
struct Loaded {
    specs: Vec<SpecChoice>,
    /// the spec the build was saved on in Path of Building
    active: usize,
}

#[derive(Serialize)]
struct Setup {
    /// the Loadout's name; empty for a new one
    name: String,
    /// the Characters the app already tracks points for (lowercased), so the Build
    /// section can offer to keep them
    known: Vec<String>,
    input: String,
    account: String,
    character: String,
    spec: usize,
    taken: usize,
    /// Ascendancy points taken
    asc_taken: usize,
    /// how many Next points the panel shows
    points: usize,
    /// the Run timer counts and shows (Settings)
    run_timer: bool,
    specs: Vec<SpecChoice>,
    tree_version: String,
    /// the Client.txt being followed; None when none was found
    log_path: Option<String>,
}

pub enum Msg {
    Hotkey,
    /// +1 in, -1 out, 0 back to the whole spec
    Zoom(i8),
    /// move the zoomed Mini-tree view: (x, y) steps
    Pan(i8, i8),
    /// the Gem panel hotkey
    GemHotkey,
    /// the Guide panel hotkey
    GuideHotkey,
    /// the frontmost app, and its window frame when it's the game
    Frontmost(String, Option<gamewin::Frame>),
    /// the player saved new key binds
    Rebind(Box<keys::Binds>),
}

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

/// Imports the Character's gems in the background. `asked` (Save, Re-sync) skips the
/// throttle; area changes and opening the Gems section don't.
fn import_gems<R: tauri::Runtime>(handle: &AppHandle<R>, asked: bool) {
    let job = {
        let st = handle.state::<AppState>();
        let mut st = st.locked();
        let s = &st.saved;
        let ready = s.build.is_some() && !s.account.is_empty() && !s.character.is_empty();
        let recent = st.gems.tried.is_some_and(|t| t.elapsed() < GEMS_EVERY);
        if !ready || st.gems.busy || (recent && !asked) {
            None
        } else {
            let (account, character) = (s.account.clone(), s.character.clone());
            st.gems.busy = true;
            st.gems.tried = Some(std::time::Instant::now());
            st.gems_job += 1;
            Some((account, character, st.gems_job))
        }
    };
    let Some((account, character, job)) = job else { return };
    let _ = handle.emit("gems", ());
    let app = handle.clone();
    std::thread::spawn(move || {
        let got = poeapi::items(&account, &character);
        let st = app.state::<AppState>();
        let mut st = st.locked();
        // the Character changed while importing: this answer is someone else's. A newer
        // import (after a Loadout switch) owns `busy`; the windows still hear it ended.
        let latest = st.gems_job == job;
        if latest {
            st.gems.busy = false;
        }
        if !latest || st.saved.character != character || st.saved.account != account {
            drop(st);
            let _ = app.emit("gems", ());
            return;
        }
        match got {
            Ok(poeapi::Imported { gems: owned, level, league, resists }) => {
                if let Some(league) = league.filter(|l| *l != st.saved.league) {
                    st.saved.league = league;
                    let _ = store::save(&st.path, &st.saved);
                    let _ = app.emit("items", ());
                }
                if level.is_some() && st.saved.guide_progress().level != level {
                    st.saved.guide_mut().level = level;
                    let _ = store::save(&st.path, &st.saved);
                }
                st.gems.owned = Some(owned);
                st.gems.resists = Some(resists);
                st.gems.at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                st.gems.error = None;
            }
            Err(e) => st.gems.error = Some(e),
        }
        drop(st);
        let _ = app.emit("gems", ());
        // gems now socketed, and the Character's level
        let _ = app.emit("guide", ());
    });
}

/// What the Gems section (and later the Gem panel) shows.
#[derive(Serialize)]
struct GemsView {
    skill_sets: Vec<String>,
    skill_set: Option<usize>,
    chosen: Option<gems::Chosen>,
    spec: String,
    character: String,
    /// None until an import has worked
    comparison: Option<gems::Comparison>,
    /// the Skill set alone, when there's nothing to compare against
    groups: Vec<gems::GroupRow>,
    as_of: Option<u64>,
    busy: bool,
    /// why gems can't be compared (no account, private profile…)
    notice: Option<String>,
    prices: PricesView,
}

fn gems_view_of(app: &App) -> Option<GemsView> {
    let s = &app.saved;
    let build = s.build.as_ref()?;
    let spec = build.specs.get(s.spec)?;
    let chosen = gems::choose(build, s.spec, s.skill_set);
    let set = chosen.and_then(|(i, _)| build.skill_sets.get(i));
    let mut comparison = match (set, &app.gems.owned) {
        (Some(set), Some(owned)) => Some(gems::compare(set, owned)),
        _ => None,
    };
    let mut groups = match (set, &comparison) {
        (Some(set), None) => gems::compare(set, &[]).groups,
        _ => Vec::new(),
    };
    if let Some(table) = prices_for(app) {
        let rows = comparison.as_mut().map(|c| &mut c.groups).unwrap_or(&mut groups);
        for r in rows.iter_mut().flat_map(|g| g.gems.iter_mut()) {
            r.price = table.gem(&r.name, r.support, r.want_level, r.want_quality);
        }
    }
    let notice = if build.skill_sets.is_empty() {
        Some(i18n::tr("msg.noGems", &[]))
    } else if s.account.is_empty() {
        Some(i18n::tr("msg.gemsNeedAccount", &[]))
    } else {
        app.gems.error.as_ref().map(|e| {
            if poeapi::is_private(e) {
                i18n::tr("msg.gemsPrivate", &[])
            } else {
                i18n::tr("msg.gemsFailed", &[("error", e)])
            }
        })
    };
    Some(GemsView {
        skill_sets: build.skill_sets.iter().map(|t| pob::clean_title(&t.title)).collect(),
        skill_set: chosen.map(|(i, _)| i),
        chosen: chosen.map(|(_, c)| c),
        spec: spec.title.clone(),
        character: s.character.clone(),
        comparison,
        groups,
        as_of: app.gems.at,
        busy: app.gems.busy,
        notice,
        prices: prices_view(app),
    })
}

/// The league Trade links and prices are for: the Character's, else this season's.
fn trade_league(app: &App) -> String {
    if app.saved.league.is_empty() { app.season_league.clone().unwrap_or_default() } else { app.saved.league.clone() }
}

/// The checked prices, when they're for the league shown.
fn prices_for(app: &App) -> Option<&prices::Table> {
    app.prices.table.as_ref().filter(|t| t.league == trade_league(app))
}

fn prices_view(app: &App) -> PricesView {
    let league = trade_league(app);
    let table = prices_for(app);
    PricesView {
        can: !league.is_empty() && prices::tradeable(&league),
        busy: app.prices.busy,
        at: table.map(|t| t.at),
        divine: table.and_then(|t| t.divine),
        // a failed check for another league says nothing about this one
        error: app.prices.error.as_ref().filter(|(l, _)| *l == league).map(|(_, e)| e.clone()),
        few: prices::FEW,
    }
}

/// Check prices: poe.ninja's for the league, unless the last check is under five minutes old.
#[tauri::command]
fn check_prices(app: AppHandle, state: State<'_, AppState>) {
    let mut st = state.locked();
    let league = trade_league(&st);
    if st.prices.busy || league.is_empty() || !prices::tradeable(&league) {
        return;
    }
    if prices_for(&st).is_some_and(|t| now_secs().saturating_sub(t.at) < PRICES_EVERY) {
        return;
    }
    st.prices.busy = true;
    st.prices.error = None;
    drop(st);
    let _ = app.emit("items", ());
    let _ = app.emit("gems", ());
    std::thread::spawn(move || {
        let result = prices::fetch(&league, now_secs());
        let st = app.state::<AppState>();
        let mut st = st.locked();
        st.prices.busy = false;
        match result {
            Ok(table) => st.prices.table = Some(table),
            Err(e) => st.prices.error = Some((league, e)),
        }
        drop(st);
        let _ = app.emit("items", ());
        let _ = app.emit("gems", ());
    });
}

// The view commands run `async`: off the main thread, which drives every window, since
// building a view takes a few milliseconds under the state lock.
#[tauri::command(async)]
fn gems_view(state: State<'_, AppState>) -> Option<GemsView> {
    gems_view_of(&state.locked())
}

/// The Gems section opened: import again if the last import is over a minute old.
#[tauri::command]
fn refresh_gems(app: AppHandle) {
    import_gems(&app, false);
}

/// The player's Skill set pick; None follows the Tree spec again.
#[tauri::command]
fn set_skill_set(skill_set: Option<usize>, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    st.saved.skill_set = skill_set;
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("gems", ());
    Ok(())
}

/// What the Items section shows.
#[derive(Serialize)]
struct ItemsView {
    item_sets: Vec<String>,
    item_set: Option<usize>,
    chosen: Option<gems::Chosen>,
    spec: String,
    /// the league Trade links search; empty until one is known
    league: String,
    groups: items::Groups,
    notice: Option<String>,
    prices: PricesView,
}

fn items_view_of(app: &App) -> Option<ItemsView> {
    let s = &app.saved;
    let build = s.build.as_ref()?;
    let spec = build.specs.get(s.spec)?;
    let chosen = items::choose(build, s.spec, s.item_set);
    let league = trade_league(app);
    let mut groups = chosen.map(|(i, _)| items::groups(build, i, s.spec, if league.is_empty() { "Standard" } else { &league })).unwrap_or_default();
    let notice = if !build.has_items {
        Some(i18n::tr("msg.readingItems", &[]))
    } else if build.item_sets.is_empty() {
        Some(i18n::tr("msg.noItems", &[]))
    } else {
        None
    };
    if let Some(table) = prices_for(app) {
        for r in groups.gear.iter_mut().chain(&mut groups.flasks).chain(&mut groups.jewels) {
            if r.rarity == items::Rarity::Unique {
                r.price = table.unique(&r.title, Some(&r.base).filter(|b| !b.is_empty()).map(|b| b.as_str()));
            }
        }
    }
    Some(ItemsView {
        prices: prices_view(app),
        item_sets: build.item_sets.iter().map(|t| pob::clean_title(&t.title)).collect(),
        item_set: chosen.map(|(i, _)| i),
        chosen: chosen.map(|(_, c)| c),
        spec: spec.title.clone(),
        league,
        groups,
        notice,
    })
}

#[tauri::command(async)]
fn items_view(state: State<'_, AppState>) -> Option<ItemsView> {
    items_view_of(&state.locked())
}

/// The Items section opened: without a Character's league, learn this season's once, for Trade links.
#[tauri::command]
fn refresh_items(app: AppHandle, state: State<'_, AppState>) {
    let mut st = state.locked();
    if !st.saved.league.is_empty() || st.season_tried {
        return;
    }
    st.season_tried = true;
    drop(st);
    std::thread::spawn(move || {
        let league = poeapi::season_league();
        let st = app.state::<AppState>();
        let mut st = st.locked();
        // offline or the site down: the next time the Items section opens asks again
        let Some(league) = league else {
            st.season_tried = false;
            return;
        };
        st.season_league = Some(league);
        drop(st);
        let _ = app.emit("items", ());
    });
}

/// The player's Item set pick; None follows the Tree spec again.
#[tauri::command]
fn set_item_set(item_set: Option<usize>, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    st.saved.item_set = item_set;
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("items", ());
    Ok(())
}

/// Builds saved before v0.6 kept only their trees: read the pasted build again for its
/// Skill sets (and the raw spec titles that pair with them).
fn upgrade_build<R: tauri::Runtime>(handle: AppHandle<R>) {
    let input = {
        let st = handle.state::<AppState>();
        let st = st.locked();
        match &st.saved.build {
            Some(b) if (b.skill_sets.is_empty() || !b.has_items) && !st.saved.input.is_empty() => st.saved.input.clone(),
            _ => return,
        }
    };
    std::thread::spawn(move || {
        let Ok(fresh) = pob::code_from_input(&input).and_then(|c| pob::decode(&c)) else { return };
        let st = handle.state::<AppState>();
        let mut st = st.locked();
        if st.saved.input != input {
            return;
        }
        let Some(build) = st.saved.build.as_mut() else { return };
        if build.specs.len() == fresh.specs.len() {
            for (old, new) in build.specs.iter_mut().zip(&fresh.specs) {
                old.raw_title = new.raw_title.clone();
                old.sockets = new.sockets.clone();
            }
        }
        build.skill_sets = fresh.skill_sets;
        build.active_skill_set = fresh.active_skill_set;
        build.has_items = true;
        build.items = fresh.items;
        build.item_sets = fresh.item_sets;
        build.active_item_set = fresh.active_item_set;
        let _ = store::save(&st.path, &st.saved);
        drop(st);
        let _ = handle.emit("gems", ());
        let _ = handle.emit("items", ());
    });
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
                    import_gems(&app, false);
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

/// the most Next points the Settings section lets the panel number
const MAX_POINTS: usize = 15;

fn spec_choices(build: &pob::Build) -> Vec<SpecChoice> {
    build
        .specs
        .iter()
        .map(|s| {
            let plan = tree::Plan::cached(s).ok();
            let asc = plan.as_ref().and_then(|p| p.asc.as_ref());
            SpecChoice {
                title: s.title.clone(),
                points: plan.as_ref().map_or(0, |p| p.nodes.len()),
                ascendancy: asc.map(|a| a.name.clone()),
                asc_points: asc.map_or(0, |a| a.nodes.len()),
            }
        })
        .collect()
}

fn panel_view_of(app: &App) -> Option<tree::PanelView> {
    let saved = &app.saved;
    let build = saved.build.as_ref()?;
    let spec = build.specs.get(saved.spec)?;
    let mut view = match tree::Plan::cached(spec) {
        Ok(plan) => {
            let allocated: HashSet<u32> = saved.allocated.iter().copied().collect();
            plan.view(tree::tree(), &allocated, saved.points)
        }
        Err(e) => tree::PanelView::unreadable(&spec.title, e),
    };
    view.character = saved.character.clone();
    view.next_spec = build.specs.get(saved.spec + 1).map(|s| s.title.clone());
    if let Some(note) = &app.synced {
        view.notices.insert(0, note.clone());
    }
    if let Some(other) = app.paused_for() {
        view.stopped = Some(i18n::tr("msg.paused", &[("other", &other), ("character", &saved.character)]));
        view.stopped_fix = Some("resync");
    } else if app.watching.is_none() {
        view.stopped = Some(i18n::tr("msg.noLog", &[]));
        view.stopped_fix = Some("log");
    }
    if !app.refunding.is_empty() {
        let t = tree::tree();
        let names: Vec<&str> = app.refunding.iter().filter_map(|n| t.node(*n)).map(|n| n.name.as_str()).collect();
        let when = if app.refund_unchecked || app.saved.account.is_empty() {
            i18n::tr("msg.refundResync", &[])
        } else {
            i18n::tr("msg.refundChecked", &[])
        };
        view.pending_note = Some(format!("{} ({when})", names.join(", ")));
        view.pending = app.refunding.clone();
    }
    Some(view)
}

/// Applies one Client.txt line to the Allocated nodes, then saves and redraws.
fn on_log_line<R: tauri::Runtime>(handle: &AppHandle<R>, line: &str) {
    let state = handle.state::<AppState>();
    let mut guard = state.locked();
    apply_line(handle, &mut guard, line);
}

fn apply_line<R: tauri::Runtime>(handle: &AppHandle<R>, app: &mut App, line: &str) {
    let Some(event) = clientlog::parse(line) else { return };
    let t = tree::tree();
    let changed = match event {
        clientlog::Event::LevelUp { character, level } => {
            let followed = character.eq_ignore_ascii_case(&app.saved.character);
            let mut undone = None;
            if followed {
                // it was the followed Character all along: what the log did stands
                app.unconfirmed = None;
            } else {
                // someone else was playing: what the log did since the game started wasn't the
                // followed Character's
                undone = app.undo_unconfirmed();
                if undone.is_some() {
                    let _ = store::save(&app.path, &app.saved);
                    let _ = handle.emit("guide", ());
                }
            }
            let mut changed = undone.is_some();
            // another Character with a Loadout of its own: follow it there
            if !followed {
                if let Some(i) = app.saved.latest_for(&character) {
                    if app.saved.switch_to(i).is_ok() {
                        app.playing = Some(character.clone());
                        switched(handle, app);
                        // the lines were this Character's: they count here
                        for l in undone.take().unwrap_or_default() {
                            apply_line(handle, app, &l);
                        }
                    }
                }
            }
            if character.eq_ignore_ascii_case(&app.saved.character) {
                app.saved.guide_mut().level = Some(level);
                let _ = store::save(&app.path, &app.saved);
                let _ = handle.emit("guide", ());
            }
            changed |= app.playing.as_deref() != Some(character.as_str());
            app.playing = Some(character);
            changed
        }
        // the game started: whoever plays now is anyone's guess until a level-up says
        clientlog::Event::Opened => {
            if let Some(timer) = app.saved.guide_mut().timer.as_mut() {
                timer.last = None;
            }
            let was_paused = app.paused_for().is_some();
            app.playing = None;
            was_paused
        }
        _ if app.paused_for().is_some() => false,
        clientlog::Event::Allocated { id, name } => {
            app.note_unconfirmed(line, true);
            let Some(build) = app.saved.build.as_ref() else { return };
            let Some(Ok(plan)) = build.specs.get(app.saved.spec).map(tree::Plan::cached) else { return };
            let have: HashSet<u32> = app.saved.allocated.iter().copied().collect();
            // the candidates only when the log's id isn't on the tree, which is rare
            let candidates = std::iter::once(()).flat_map(|_| plan.candidates(t, &have));
            match t.node_for_log(&id, &name, candidates) {
                // nodes the app doesn't track (Bloodlines, cluster jewels) are left out
                Some(hash) if t.knows(hash) && !have.contains(&hash) => {
                    app.saved.allocated.push(hash);
                    true
                }
                // taking back a node that was waiting to be refunded: it stays
                Some(hash) if app.refunding.contains(&hash) => {
                    app.refunding.retain(|n| *n != hash);
                    true
                }
                _ => false,
            }
        }
        // logged on the click, before Apply or Cancel: keep the node until an import says
        clientlog::Event::Unallocated { id, name } => {
            app.note_unconfirmed(line, true);
            let have = app.saved.allocated.clone();
            match t.node_for_log(&id, &name, have) {
                Some(hash) if app.saved.allocated.contains(&hash) && !app.refunding.contains(&hash) => {
                    app.refunding.push(hash);
                    true
                }
                _ => false,
            }
        }
        clientlog::Event::Entered { area, level, at } => {
            app.note_unconfirmed(line, false);
            app.area = Some((area.clone(), level));
            if let Some(at) = at.filter(|_| !app.saved.run_timer_off) {
                let route = guide::route();
                let mut timer = app.saved.guide_progress().timer;
                let finished = guide::tick(&mut timer, &area, guide::timer_act(route, &area), at);
                for a in finished {
                    let took = timer.as_ref().and_then(|t| t.act_time(a));
                    let best = &mut app.saved.best_acts;
                    if best.len() <= a as usize {
                        best.resize(a as usize + 1, None);
                    }
                    if let Some(took) = took.filter(|t| best[a as usize].is_none_or(|b| *t < b)) {
                        best[a as usize] = Some(took);
                    }
                }
                app.saved.guide_mut().timer = timer;
                app.timer_wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                let _ = store::save(&app.path, &app.saved);
            }
            // the log handler holds the state: import once it lets go
            let h = handle.clone();
            std::thread::spawn(move || import_gems(&h, false));
            let progress = app.saved.guide_progress();
            let route = guide::route();
            let steps = guide::steps(route, &progress.options);
            let step = guide::advance(&steps, progress.step, &area, route.is_town(&area));
            if step != progress.step {
                app.saved.guide_mut().step = step;
                let _ = store::save(&app.path, &app.saved);
            }
            // the new area's level, even when the step stays
            let _ = handle.emit("guide", ());
            let s = &app.saved;
            let spec = s.build.as_ref().and_then(|b| b.specs.get(s.spec));
            let idle = app.refund_job != Some(app.epoch);
            // refunds to settle, or points taken before the log said who is playing: the
            // profile says what the followed Character's tree really holds
            let refunds = !app.refunding.is_empty() && !app.refund_unchecked;
            let unsure = app.unconfirmed.as_ref().is_some_and(|u| u.passives);
            if let Some(spec) = spec.filter(|_| idle && (refunds || unsure) && !s.account.is_empty()) {
                let job = (s.account.clone(), s.character.clone(), spec.clone());
                app.refund_job = Some(app.epoch);
                settle_refunds(handle, job, app.epoch, app.refunding.clone());
            }
            false
        }
    };
    if changed {
        app.synced = None;
        let _ = store::save(&app.path, &app.saved);
        emit_plan(handle, panel_view_of(app));
    }
}

/// Imports the Character from pathofexile.com to learn which pending refunds (`sent`)
/// were applied. When it can't, the refunds wait for a Re-sync. `epoch` is the Loadout's
/// when it started: if another became active since, the answer isn't its.
fn settle_refunds<R: tauri::Runtime>(handle: &AppHandle<R>, (account, character, spec): (String, String, pob::Spec), epoch: u64, sent: Vec<u32>) {
    let app = handle.clone();
    std::thread::spawn(move || {
        let imported = import_allocated(&account, &character, &spec);
        let st = app.state::<AppState>();
        let mut st = st.locked();
        if st.refund_job == Some(epoch) {
            st.refund_job = None;
        }
        if st.epoch != epoch {
            return;
        }
        match imported {
            Ok(allocated) => {
                st.saved.allocated = allocated;
                // refunds clicked after the import set out wait for the next area change
                let App { refunding, saved, unconfirmed, .. } = &mut *st;
                refunding.retain(|n| !sent.contains(n) && saved.allocated.contains(n));
                // the profile is the followed Character's whoever plays: undoing goes back to it
                if let Some(u) = unconfirmed.as_mut() {
                    u.allocated = saved.allocated.clone();
                    u.refunding = refunding.clone();
                    u.passives = false;
                }
                let _ = store::save(&st.path, &st.saved);
            }
            Err(_) => {
                if !sent.is_empty() {
                    st.refund_unchecked = true;
                }
                // a private profile: don't ask again every area change
                if let Some(u) = st.unconfirmed.as_mut() {
                    u.passives = false;
                }
            }
        }
        emit_plan(&app, panel_view_of(&st));
    });
}

/// Tells the windows the points changed: the Corner panel draws the view it's sent, and the
/// Main window fetches what it shows. The Gem and Guide panels have events of their own.
/// The two events need different names: a page's global `listen` hears an event sent to any
/// window, so a shared name let the Main window's empty one blank the Corner panel.
/// Sends every view again, so text Rust wrote into them follows a new Language.
fn refresh_views(app: &AppHandle) {
    let view = app.try_state::<AppState>().and_then(|st| panel_view_of(&st.locked()));
    emit_plan(app, view);
    for event in ["gems", "items", "guide"] {
        let _ = app.emit(event, ());
    }
}

fn emit_plan<R: tauri::Runtime>(handle: &AppHandle<R>, view: Option<tree::PanelView>) {
    let _ = handle.emit_to("corner", "plan", view);
    let _ = handle.emit_to("main", "points_changed", ());
}

/// Follows Client.txt for the app's lifetime, switching files when the player picks another.
fn follow_log(handle: AppHandle) {
    loop {
        let path = handle.state::<AppState>().locked().log_path();
        {
            let state = handle.state::<AppState>();
            let mut app = state.locked();
            if app.watching != path {
                app.watching = path.clone();
                emit_plan(&handle, panel_view_of(&app));
            }
        }
        let Some(path) = path else {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        };
        let watched = path.clone();
        clientlog::follow(
            &path,
            |line| on_log_line(&handle, line),
            || {
                let app = handle.state::<AppState>();
                let app = app.locked();
                // switch when the player picks another file, or, when they haven't picked
                // one, when the game starts writing a different usual log
                let still = match &app.saved.log_path {
                    Some(p) => *p == watched,
                    None => clientlog::find().is_none_or(|p| p == watched),
                };
                still && watched.is_file()
            },
        );
    }
}

#[tauri::command]
async fn load_build(input: String, state: State<'_, AppState>) -> Result<Loaded, String> {
    let fetched = input.clone();
    let build = tauri::async_runtime::spawn_blocking(move || pob::decode(&pob::code_from_input(&fetched)?))
        .await
        .map_err(|e| e.to_string())??;
    let loaded = Loaded { specs: spec_choices(&build), active: build.active };
    state.locked().pending = Some((input, build));
    Ok(loaded)
}

/// The spec's points in the order the panel will suggest them.
#[tauri::command(async)]
fn spec_order(spec: usize, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let app = state.locked();
    let build = app.pending.as_ref().map(|(_, b)| b).or(app.saved.build.as_ref()).ok_or_else(|| i18n::tr("msg.noBuild", &[]))?;
    let plan = tree::Plan::cached(build.specs.get(spec).ok_or_else(|| i18n::tr("msg.noSuchSpec", &[]))?)?;
    let t = tree::tree();
    Ok(plan.order(t, &HashSet::new()).iter().filter_map(|id| t.nodes.get(id)).map(|n| n.name.clone()).collect())
}

#[tauri::command(async)]
fn current_setup(state: State<'_, AppState>) -> Setup {
    current_setup_of(&state.locked())
}

fn current_setup_of(app: &App) -> Setup {
    let saved = &app.saved;
    let view = panel_view_of(app);
    Setup {
        name: saved.loadouts.get(saved.active).map(|l| l.name.clone()).unwrap_or_default(),
        known: saved.known_characters(),
        input: saved.input.clone(),
        account: saved.account.clone(),
        character: saved.character.clone(),
        spec: saved.spec,
        taken: view.as_ref().map_or(0, |v| v.done),
        asc_taken: view.and_then(|v| v.asc).map_or(0, |a| a.done),
        points: saved.points,
        run_timer: !saved.run_timer_off,
        specs: saved.build.as_ref().map(spec_choices).unwrap_or_default(),
        tree_version: tree::tree().version.clone(),
        log_path: app.watching.clone().or_else(|| app.log_path()).map(|p| p.display().to_string()),
    }
}

#[tauri::command]
fn key_binds(state: State<'_, AppState>) -> keys::Binds {
    state.locked().saved.binds.clone()
}

/// Saves new key binds and listens for them at once; None puts back the defaults.
#[tauri::command]
fn set_binds(binds: Option<keys::Binds>, app: AppHandle, state: State<'_, AppState>) -> Result<keys::Binds, String> {
    let binds = binds.unwrap_or_default();
    binds.check()?;
    let mut guard = state.locked();
    guard.saved.binds = binds.clone();
    store::save(&guard.path, &guard.saved)?;
    let _ = app.state::<KeyTx>().0.locked().send(Msg::Rebind(Box::new(binds.clone())));
    let _ = app.emit("binds", &binds);
    Ok(binds)
}

/// Lets the player pick Client.txt when it isn't in a usual install folder.
#[tauri::command]
async fn choose_log(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().set_title(i18n::tr("msg.findLog", &[])).blocking_pick_file();
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let mut guard = state.locked();
    guard.saved.log_path = Some(path.clone());
    store::save(&guard.path, &guard.saved)?;
    Ok(Some(path.display().to_string()))
}

const CLASSES: [&str; 7] = ["Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow"];

/// The Character's allocated nodes, imported from pathofexile.com.
fn import_allocated(account: &str, character: &str, spec: &pob::Spec) -> Result<Vec<u32>, String> {
    let t = tree::tree();
    let plan = tree::Plan::cached(spec)?;
    let passives = poeapi::passives(account, character)?;
    if passives.class_id != spec.class_id {
        let other = i18n::tr("msg.anotherClass", &[]);
        let class = |id: u32| CLASSES.get(id as usize).copied().unwrap_or(&other).to_string();
        return Err(i18n::tr(
            "msg.otherClass",
            &[("character", &character), ("class", &class(passives.class_id)), ("spec_class", &class(spec.class_id))],
        ));
    }
    let mut allocated: Vec<u32> = plan.allocated_from_import(t, &passives.hashes).into_iter().collect();
    allocated.sort_unstable();
    Ok(allocated)
}

/// Lists the account's characters for the Build section.
#[tauri::command]
async fn find_characters(account: String) -> Result<Vec<poeapi::Character>, String> {
    tauri::async_runtime::spawn_blocking(move || poeapi::characters(&account)).await.map_err(|e| e.to_string())?
}

fn switched_under() -> String {
    i18n::tr("msg.switchedUnder", &[])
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
    state: State<'_, AppState>,
) -> Result<(), String> {
    let (account, character) = (account.trim().to_string(), character.trim().to_string());
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(i18n::tr("build.nameIt", &[]));
    }
    let (chosen, kept, tracked, epoch) = {
        let st = state.locked();
        if st.editor_epoch.is_some_and(|e| e != st.epoch) {
            return Err(switched_under());
        }
        // a new Loadout has only the build loaded for it, never the active one's
        let saved_build = if create { None } else { st.saved.build.as_ref() };
        let build = st.pending.as_ref().map(|(_, b)| b).or(saved_build).ok_or_else(|| i18n::tr("msg.loadFirst", &[]))?;
        let tracked = st.saved.tracked(&character);
        if keep && tracked.is_none() {
            return Err(i18n::tr("msg.noPointsFor", &[("character", &character)]));
        }
        // re-saving the same spec with the taken count as it stands (say, to fix the
        // character name) keeps the exact points, not the first ones in order
        let view = panel_view_of(&st);
        let unchanged = st.pending.is_none()
            && spec == st.saved.spec
            && taken.is_some()
            && taken == view.as_ref().map(|v| v.done)
            && asc_taken.unwrap_or(0) == view.and_then(|v| v.asc).map_or(0, |a| a.done);
        let kept = if keep { tracked.as_ref().map(|t| t.allocated.clone()) } else { unchanged.then(|| st.saved.allocated.clone()) };
        (build.specs.get(spec).ok_or_else(|| i18n::tr("msg.pickSpec", &[]))?.clone(), kept, tracked, st.epoch)
    };
    let allocated = match (kept, taken) {
        (Some(kept), _) => kept,
        (None, Some(taken)) => {
            let plan = tree::Plan::cached(&chosen)?;
            let mut allocated: Vec<u32> = plan.seed(tree::tree(), taken, asc_taken.unwrap_or(0)).into_iter().collect();
            allocated.sort_unstable();
            allocated
        }
        (None, None) => {
            let (a, c) = (account.clone(), character.clone());
            tauri::async_runtime::spawn_blocking(move || import_allocated(&a, &c, &chosen))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| if poeapi::is_private(&e) { e } else { i18n::tr("msg.orByHand", &[("error", &e)]) })?
        }
    };
    let mut guard = state.locked();
    let st = &mut *guard;
    // the game log switched Loadouts while importing: these points are for the one being edited
    if st.epoch != epoch {
        return Err(i18n::tr("msg.changedWhileImporting", &[]));
    }
    st.epoch += 1;
    st.editor_epoch = None;
    if create {
        st.saved.new_loadout(false);
        st.gems = Gems::default();
    }
    let new_build = st.pending.is_some();
    if let Some((input, build)) = st.pending.take() {
        st.saved.input = input;
        st.saved.build = Some(build);
    }
    // a new Build or Tree spec follows its paired Skill set again
    if new_build || spec != st.saved.spec {
        st.saved.skill_set = None;
        st.saved.item_set = None;
    }
    // another Character's gems and league aren't this one's
    if character != st.saved.character || account != st.saved.account {
        st.gems = Gems::default();
        st.saved.league = tracked.map(|t| t.league).unwrap_or_default();
    }
    st.saved.spec = spec;
    st.saved.account = account;
    st.saved.character = character;
    st.saved.allocated = allocated;
    let active = st.saved.active;
    st.saved.rename_loadout(active, &name)?;
    st.refunding.clear();
    st.refund_unchecked = false;
    // saving (or re-syncing) says the Character is the one playing
    st.playing = Some(st.saved.character.clone());
    st.unconfirmed = None;
    st.synced = None;
    loadouts_changed(&app, st)?;
    emit_plan(&app, panel_view_of(st));
    drop(guard);
    let _ = app.emit("items", ());
    let _ = app.emit("guide", ());
    let _ = app.emit("gems", ());
    import_gems(&app, true);
    Ok(())
}

/// How many Next points the panel numbers: saved as soon as the player changes it.
#[tauri::command]
fn set_points(points: usize, app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    let mut guard = state.locked();
    let st = &mut *guard;
    st.saved.points = points.clamp(1, MAX_POINTS);
    store::save(&st.path, &st.saved)?;
    emit_plan(&app, panel_view_of(st));
    Ok(st.saved.points)
}

/// The Settings Run timer switch. Off, the timer stops counting and leaves the Guide section
/// and the Guide panel until it's turned on again; the times so far are kept. Back on, it
/// starts counting at the next area change, so the time it was off isn't counted.
#[tauri::command]
fn set_run_timer(on: bool, app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    let mut st = state.locked();
    st.saved.run_timer_off = !on;
    if let Some(timer) = st.saved.guide_mut().timer.as_mut() {
        timer.last = None;
    }
    st.timer_wall = None;
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("guide", ());
    Ok(on)
}

/// Every page's strings in the current Language, and the choices for the Settings picker.
#[tauri::command]
fn i18n(state: State<'_, AppState>) -> i18n::Strings {
    i18n::strings(state.locked().saved.language.clone())
}

/// The Settings Language picker: a language's tag, or None to follow the system. Saved at once;
/// every window and the tray switch straight away.
#[tauri::command]
fn set_language(language: Option<String>, app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let lang = {
        let mut guard = state.locked();
        let st = &mut *guard;
        st.saved.language = language;
        store::save(&st.path, &st.saved)?;
        i18n::apply(st.saved.language.as_deref())
    };
    translate_tray(&app);
    let _ = app.emit("language", &lang);
    // messages Rust wrote into the panels' views come again in the new language
    refresh_views(&app);
    Ok(lang)
}

/// The Main window's Re-sync character button.
#[tauri::command]
fn resync_character(app: AppHandle) {
    resync(&app);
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
        available: st.update_offer.as_ref().map(|u| u.version.clone()),
    }
}

/// What's new since the version the player last ran; empty once they've closed it.
#[tauri::command]
fn whats_new(state: State<'_, AppState>) -> Vec<changelog::Entry> {
    let st = state.locked();
    st.whats_new.iter().map(|e| changelog::Entry { version: e.version.clone(), changes: e.changes.clone() }).collect()
}

/// The player closed the What's new pop-up: it won't show again until the next version.
#[tauri::command]
fn whats_new_seen(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    st.whats_new.clear();
    st.saved.seen_version = app.package_info().version.to_string();
    store::save(&st.path, &st.saved)
}

/// The player asked to update now: download and install the offered version, then restart
/// into it. (On Windows the installer closes the app itself.)
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app.state::<AppState>().locked().update_offer.clone().ok_or_else(|| i18n::tr("msg.noUpdate", &[]))?;
    let _ = app.emit("update_progress", &update.version);
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| i18n::tr("msg.updateFailed", &[("error", &e)]))?;
    app.restart();
}

#[tauri::command]
fn restart_to_update(app: AppHandle) {
    app.restart();
}

/// Opens a link in the player's browser. Only Trade links and pages of Cyclon's guide (the
/// Leveling guide's "Cyclon's notes"): the app opens nothing else.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    let ok = ["https://www.pathofexile.com/trade/search/", "https://www.definitivguide.com/docs/PoE1/"]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
        .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_alphanumeric() || "-_.~%/".contains(c)));
    if !ok {
        return Err(i18n::tr("msg.notALink", &[]));
    }
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(&url).spawn().map(|_| ()).map_err(|e| i18n::tr("msg.noBrowser", &[("error", &e)]))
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

/// Re-sync character: imports again when there's an account; without one, or
/// when the import fails, opens the Main window's Build section instead.
/// Why a Re-sync failed; `needs_account` sends the player to type it.
#[derive(Serialize, Clone)]
struct ResyncError {
    message: String,
    needs_account: bool,
}

fn resync(app: &AppHandle) {
    let job = {
        let st = app.state::<AppState>();
        let st = st.locked();
        let s = &st.saved;
        match s.build.as_ref().and_then(|b| b.specs.get(s.spec)) {
            Some(spec) if !s.account.is_empty() && !s.character.is_empty() => {
                Some((s.account.clone(), s.character.clone(), spec.clone(), st.epoch))
            }
            _ => None,
        }
    };
    if job.is_some() {
        import_gems(app, true);
    }
    let Some((account, character, spec, epoch)) = job else {
        let has_build = app.state::<AppState>().locked().saved.build.is_some();
        if has_build {
            emit_main(app, "resync_error", ResyncError { message: i18n::tr("msg.resyncNeedsAccount", &[]), needs_account: true });
        }
        return open_main(app, Some("build"));
    };
    let app = app.clone();
    std::thread::spawn(move || match import_allocated(&account, &character, &spec) {
        Ok(allocated) => {
            let st = app.state::<AppState>();
            let mut st = st.locked();
            // another Loadout became active while importing: these points aren't its
            if st.epoch != epoch {
                drop(st);
                emit_main(&app, "resynced", i18n::tr("msg.resyncStopped", &[]));
                return;
            }
            st.saved.allocated = allocated;
            st.playing = Some(character.clone());
            st.unconfirmed = None;
            st.refunding.clear();
            st.refund_unchecked = false;
            st.synced = Some(i18n::tr("msg.resyncedFrom", &[("character", &character)]));
            let _ = store::save(&st.path, &st.saved);
            emit_plan(&app, panel_view_of(&st));
            emit_main(&app, "resynced", i18n::tr("msg.resynced", &[("character", &character)]));
        }
        Err(e) => {
            emit_main(&app, "resync_error", ResyncError { message: i18n::tr("msg.resyncFailed", &[("error", &e)]), needs_account: false });
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || open_main(&handle, Some("build")));
        }
    });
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

/// The Leveling guide for the Character: every Guide step for its switches, and where it is.
#[derive(Serialize)]
struct GuideView {
    /// every step, or only the current one when asked for `current` (none once done)
    steps: Vec<guide::Step>,
    /// how many steps the whole campaign has
    total: usize,
    /// the current step; `total` when the campaign is done
    step: usize,
    options: guide::Options,
    character: String,
    /// the exile-leveling commit the route came from
    source: String,
    /// the acts written after Cyclon's guide, each with the page it follows
    cyclon: std::collections::HashMap<String, String>,
    /// the Character's level, when known
    level: Option<u32>,
    /// the level of the zone the player is in (None in towns and hideouts)
    area_level: Option<u32>,
    /// the Character levels that get full experience in that zone
    exp_levels: Option<(u32, u32)>,
    /// the Build has gems the guide can pick (false: no Build, or no gem the route gives)
    gems: bool,
    /// passive points: on the tree against what the level and the quests so far give
    points: Option<PointsCheck>,
    /// resistances from the worn gear with Kitava's penalty, from Act 5 on
    resists: Option<Resists>,
    /// the campaign's play time
    timer: Option<TimerView>,
}

#[derive(Serialize)]
struct PointsCheck {
    /// main-tree points the tracker counts as allocated (masteries included)
    tree: usize,
    /// one per level after the first
    levels: u32,
    /// from quests handed in before the current step
    quests: u32,
}

#[derive(Serialize)]
struct Resists {
    /// fire, cold, lightning, chaos from the worn gear
    gear: [i32; 4],
    /// Kitava's penalty to every resistance at this point of the campaign
    penalty: i32,
    /// the penalty is the one the next Kitava fight brings (Acts 5 and 10), not yet taken
    upcoming: bool,
}

#[derive(Serialize)]
struct TimerView {
    played: u64,
    /// seconds since 1970 of the last area change, to keep counting from, while the game
    /// runs; None after it restarted
    since: Option<u64>,
    /// each finished act: (act, seconds it took, the fastest it ever took)
    acts: Vec<(u8, u64, Option<u64>)>,
    break_secs: u64,
}

#[tauri::command(async)]
/// `current`: only the current step, for the Guide panel, which shows nothing else. The
/// whole campaign is ~125 KB of JSON, sent again on every area change.
fn guide_view(current: Option<bool>, state: State<'_, AppState>) -> GuideView {
    guide_view_of(&state.locked(), current == Some(true))
}

fn guide_view_of(st: &App, current: bool) -> GuideView {
    let route = guide::route();
    let progress = st.saved.guide_progress();
    let mut steps = guide::steps(route, &progress.options);
    let plan = gem_plan(st);
    if let Some(plan) = &plan {
        guide::pick_gems(route, &mut steps, plan);
    }
    // before the first area change since the app started: the area the last step entered.
    // None in towns and hideouts, which give no experience to judge.
    let area = st.area.clone().or_else(|| {
        let last = steps.get(progress.step.checked_sub(1)?)?.to.clone()?;
        let level = route.areas.get(&last)?.level;
        Some((last, level))
    });
    let area_level = area.filter(|(id, _)| !route.is_town(id)).map(|(_, level)| level);
    let (total, step) = (steps.len(), progress.step.min(steps.len()));
    let points = progress.level.filter(|_| st.saved.build.is_some()).map(|level| {
        let t = tree::tree();
        let tree = st.saved.allocated.iter().filter(|n| t.nodes.get(n).is_some_and(|n| n.kind != "start")).count();
        let quests = steps[..step].iter().flat_map(|s| &s.lines).map(|l| l.points as u32).sum();
        PointsCheck { tree, levels: level.saturating_sub(1), quests }
    });
    // the act the guide is in; the last one once the campaign is done
    let act = steps.get(step).or(steps.last()).map_or(1, |s| s.act);
    let resists = st.gems.resists.filter(|_| act >= 5).map(|gear| {
        let (penalty, upcoming) = match act {
            5 => (30, true),
            6..=9 => (30, false),
            10 => (60, true),
            _ => (60, false),
        };
        Resists { gear, penalty, upcoming }
    });
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let timer = progress.timer.as_ref().filter(|_| !st.saved.run_timer_off).map(|t| TimerView {
        played: t.played,
        since: t.last.and(st.timer_wall).map(|wall| wall.min(now)),
        acts: (1..=10).filter_map(|a| Some((a, t.act_time(a)?, st.saved.best_acts.get(a as usize).copied().flatten()))).collect(),
        break_secs: guide::BREAK_SECS,
    });
    if current {
        steps = steps.into_iter().skip(step).take(1).collect();
    }
    GuideView {
        step,
        total,
        steps,
        options: progress.options,
        character: st.saved.character.clone(),
        source: route.source.clone(),
        cyclon: route.cyclon.clone(),
        level: progress.level,
        exp_levels: area_level.map(guide::full_exp_levels),
        area_level,
        gems: plan.is_some_and(|p| !p.wanted.is_empty()),
        points,
        resists,
        timer,
    }
}

/// Puts a gem name on the clipboard for the game's search. Done here because the Guide
/// panel never takes focus, and a page without focus can't write the clipboard.
#[tauri::command]
fn copy_text(text: String, app: AppHandle) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// The Build's gems for the guide: every gem switched on in PoB across all Skill sets,
/// for the class of the Tree spec being followed.
fn gem_plan(st: &App) -> Option<guide::GemPlan> {
    let route = guide::route();
    let build = st.saved.build.as_ref()?;
    let class = CLASSES.get(build.specs.get(st.saved.spec)?.class_id as usize)?.to_string();
    let mut wanted: Vec<String> = Vec::new();
    let gems = build.skill_sets.iter().flat_map(|s| &s.groups).filter(|g| g.enabled && !g.granted).flat_map(|g| &g.gems);
    for gem in gems.filter(|g| g.enabled) {
        if let Some(id) = route.reward_id(&gem.id, &gem.name) {
            if !wanted.contains(&id) {
                wanted.push(id);
            }
        }
    }
    let socketed = st.gems.owned.iter().flatten().flat_map(|g| [Some(&g.name), g.vaal_base.as_ref()]).flatten().map(|n| n.to_lowercase()).collect();
    Some(guide::GemPlan { class, wanted, socketed })
}

/// The player moving the guide by hand: the Guide panel's ‹ › or a click in the Guide section.
#[tauri::command]
fn guide_jump(step: usize, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    let count = guide::steps(guide::route(), &st.saved.guide_progress().options).len();
    st.saved.guide_mut().step = step.min(count);
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("guide", ());
    Ok(())
}

/// New route switches. The guide keeps its place by the area the current step heads to,
/// since the switches add or remove steps before it.
#[tauri::command]
fn guide_options(options: guide::Options, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    let old = st.saved.guide_progress();
    let route = guide::route();
    let (before, after) = (guide::steps(route, &old.options), guide::steps(route, &options));
    let step = guide::same_place(&before, old.step, &after);
    let progress = st.saved.guide_mut();
    progress.options = options;
    progress.step = step;
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("guide", ());
    Ok(())
}

/// Starts the Character's run timer over: it begins again at the next area change.
#[tauri::command]
fn guide_timer_reset(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    st.saved.guide_mut().timer = None;
    st.timer_wall = None;
    store::save(&st.path, &st.saved)?;
    drop(st);
    let _ = app.emit("guide", ());
    Ok(())
}

#[tauri::command(async)]
fn panel_view(state: State<'_, AppState>) -> Option<tree::PanelView> {
    panel_view_of(&state.locked())
}

/// The Tree section: everything about the current Tree spec, away from the game.
#[derive(Serialize)]
struct BuildView {
    view: tree::PanelView,
    points: Vec<tree::ListedPoint>,
    /// the Ascendancy's points, listed apart; empty when the spec has none
    asc_points: Vec<tree::ListedPoint>,
    specs: Vec<SpecChoice>,
    spec: usize,
    character: String,
    /// the spec's class (GGG's order: 0 Scion … 6 Shadow), for the build banner's fallback portrait
    class_id: u32,
    /// the Character's level as the Client log last told it; None before the log has said
    level: Option<u32>,
}

#[tauri::command(async)]
fn build_view(state: State<'_, AppState>) -> Option<BuildView> {
    build_view_of(&state.locked())
}

fn build_view_of(app: &App) -> Option<BuildView> {
    let saved = &app.saved;
    let build = saved.build.as_ref()?;
    let allocated: HashSet<u32> = saved.allocated.iter().copied().collect();
    // an unreadable spec still opens, so the player can pick another one
    let plan = tree::Plan::cached(build.specs.get(saved.spec)?);
    let points = plan.as_ref().map(|plan| plan.points(tree::tree(), &allocated)).unwrap_or_default();
    let asc_points = plan
        .as_ref()
        .ok()
        .and_then(|p| p.asc.as_ref())
        .map(|a| a.points(tree::tree(), &allocated))
        .unwrap_or_default();
    Some(BuildView {
        view: panel_view_of(app)?,
        points,
        asc_points,
        specs: spec_choices(build),
        spec: saved.spec,
        character: saved.character.clone(),
        class_id: build.specs.get(saved.spec).map_or(0, |s| s.class_id),
        level: saved.guide_progress().level,
    })
}

/// Switches the current Tree spec; the Allocated nodes carry over.
#[tauri::command]
fn set_spec(spec: usize, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    let title = st.saved.build.as_ref().and_then(|b| b.specs.get(spec)).ok_or_else(|| i18n::tr("msg.noSuchSpec", &[]))?.title.clone();
    st.saved.spec = spec;
    st.saved.skill_set = None;
    st.saved.item_set = None;
    // imports for the old spec land nowhere; the editor open on this Loadout stays good
    let open_here = st.editor_epoch == Some(st.epoch);
    st.epoch += 1;
    if open_here {
        st.editor_epoch = Some(st.epoch);
    }
    // a hand Seed only counted the old spec's points; an import holds them all
    st.synced = st
        .saved
        .account
        .is_empty()
        .then(|| i18n::tr("msg.switchedSpec", &[("spec", &title)]));
    loadouts_changed(&app, &mut st)?;
    emit_plan(&app, panel_view_of(&st));
    drop(st);
    // the Guide's gems follow the spec's class
    for event in ["gems", "guide"] {
        let _ = app.emit(event, ());
    }
    Ok(())
}

/// Shows the Main window, at `section` ("tree", "gems", "guide", "build" or "settings") when given;
/// otherwise the page picks (Build until a build is saved, then the last section used).
/// After the active Loadout changed: the last one's runtime state goes, the new one's
/// name shows, and every window catches up. The caller holds the state, so
/// anything that locks it again runs on its own thread.
fn switched<R: tauri::Runtime>(handle: &AppHandle<R>, st: &mut App) {
    st.epoch += 1;
    st.pending = None;
    st.gems = Gems::default();
    st.refunding.clear();
    st.refund_unchecked = false;
    st.unconfirmed = None;
    let name = st.saved.loadouts.get(st.saved.active).map(store::loadout_name).unwrap_or_default();
    st.synced = Some(i18n::tr("msg.switched", &[("name", &name)]));
    let _ = store::save(&st.path, &st.saved);
    emit_plan(handle, panel_view_of(st));
    for event in ["gems", "items", "guide"] {
        let _ = handle.emit(event, ());
    }
    let _ = handle.emit("loadouts", st.saved.loadout_list());
    let h = handle.clone();
    std::thread::spawn(move || {
        upgrade_build(h.clone());
        import_gems(&h, true);
    });
}

/// Something about the Loadouts changed but not which is active: save and tell the windows.
fn loadouts_changed(handle: &AppHandle, st: &mut App) -> Result<Vec<store::LoadoutEntry>, String> {
    store::save(&st.path, &st.saved)?;
    let list = st.saved.loadout_list();
    let _ = handle.emit("loadouts", &list);
    Ok(list)
}

#[tauri::command]
fn loadouts(state: State<'_, AppState>) -> Vec<store::LoadoutEntry> {
    state.locked().saved.loadout_list()
}

fn switch_loadout_to(handle: &AppHandle, index: usize) -> Result<(), String> {
    let st = handle.state::<AppState>();
    let mut st = st.locked();
    if index == st.saved.active {
        return Ok(());
    }
    st.saved.switch_to(index)?;
    switched(handle, &mut st);
    Ok(())
}

/// Opens the Build section's editor: "new" starts empty for the active Character, "copy"
/// starts from Loadout `index` (its build loaded, nothing saved until Save), "edit" switches to
/// Loadout `index` and starts from it.
#[tauri::command]
fn open_editor(mode: String, index: usize, app: AppHandle) -> Result<Setup, String> {
    if mode == "edit" {
        switch_loadout_to(&app, index)?;
    }
    let st = app.state::<AppState>();
    let mut st = st.locked();
    st.pending = None;
    st.editor_epoch = Some(st.epoch);
    let mut setup = current_setup_of(&st);
    match mode.as_str() {
        "edit" => {}
        "new" => {
            setup.name = String::new();
            setup.input = String::new();
            setup.spec = 0;
            setup.specs = Vec::new();
            setup.taken = 0;
            setup.asc_taken = 0;
        }
        "copy" => {
            st.saved.stash();
            let l = st.saved.loadouts.get(index).ok_or_else(|| i18n::tr("msg.noSuchLoadout", &[]))?.clone();
            let build = l.build.clone().ok_or_else(|| i18n::tr("msg.nothingToCopy", &[]))?;
            setup.name = format!("{} copy", l.name);
            setup.input = l.input.clone();
            setup.account = l.account.clone();
            setup.character = l.character.clone();
            setup.spec = l.spec;
            setup.specs = spec_choices(&build);
            setup.taken = 0;
            setup.asc_taken = 0;
            st.pending = Some((l.input, build));
        }
        _ => return Err("Unknown editor mode.".into()), // never: the page only sends the three
    }
    Ok(setup)
}

/// The editor closed without saving: forget the build loaded in it.
#[tauri::command]
fn close_editor(state: State<'_, AppState>) {
    let mut st = state.locked();
    st.pending = None;
    st.editor_epoch = None;
}

#[tauri::command]
fn switch_loadout(index: usize, app: AppHandle) -> Result<(), String> {
    switch_loadout_to(&app, index)
}

#[tauri::command]
fn delete_loadout(index: usize, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut st = state.locked();
    let was = st.saved.active;
    st.saved.delete_loadout(index)?;
    if index == was {
        switched(&app, &mut st);
    } else {
        loadouts_changed(&app, &mut st)?;
    }
    Ok(())
}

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
            if st.update_offer.as_ref().is_some_and(|u| u.version == version) {
                continue;
            }
            st.update_offer = Some(update);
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
            (st.update_ready.clone(), st.update_offer.as_ref().map(|u| u.version.clone()))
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
            let mut saved = store::load(&path);
            saved.ensure_loadout();
            // binds from before a modifier was required would take a bare key from the game
            if saved.binds.repair() {
                let _ = store::save(&path, &saved);
            }
            keys::set(saved.binds.clone());
            i18n::apply(saved.language.as_deref());
            let first_run = saved.build.is_none();
            // what's new since the last version run here; a fresh install starts with nothing to show
            let current = app.package_info().version.to_string();
            let whats_new = if first_run && saved.seen_version.is_empty() {
                saved.seen_version = current.clone();
                let _ = store::save(&path, &saved);
                Vec::new()
            } else if saved.seen_version != current {
                changelog::since(changelog::bundled(), &saved.seen_version, &current)
            } else {
                Vec::new()
            };
            let show_whats_new = !whats_new.is_empty();
            app.manage(Mutex::new(App::new(path, saved, whats_new)));
            upgrade_build(app.handle().clone());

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
            std::thread::spawn(move || follow_log(handle));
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

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_app, MockRuntime};

    #[test]
    fn a_price_check_error_shows_only_for_its_league() {
        let saved = store::Saved { league: "Keepers".into(), ..Default::default() };
        let mut app = App::new(PathBuf::from("unused.json"), saved, Vec::new());
        app.prices.error = Some(("Keepers".into(), "poe.ninja is down".into()));
        assert_eq!(prices_view(&app).error.as_deref(), Some("poe.ninja is down"));
        app.saved.league = "Hardcore Keepers".into();
        assert_eq!(prices_view(&app).error, None);
    }

    const HEAD: &str = "2026/11/10 12:06:02 3336199872 e63da844 [INFO Client 54611] ";
    const OPENED: &str = "2026/11/10 12:00:00 ***** LOG FILE OPENING *****";
    const SPEC: usize = 1;

    fn build() -> pob::Build {
        pob::decode(include_str!("../tests/pohx-rf.txt")).unwrap()
    }

    fn seeded(build: &pob::Build) -> Vec<u32> {
        let plan = tree::Plan::cached(&build.specs[SPEC]).unwrap();
        let mut a: Vec<u32> = plan.seed(tree::tree(), 3, 0).into_iter().collect();
        a.sort_unstable();
        a
    }

    /// "Main" followed with 3 points taken; with `alt`, "Alt" has a Loadout of its own too.
    fn fixture(name: &str, alt: bool) -> (tauri::App<MockRuntime>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("poe-tracker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let b = build();
        let mut saved = store::Saved { build: Some(b.clone()), spec: SPEC, character: "Main".into(), allocated: seeded(&b), ..Default::default() };
        saved.ensure_loadout();
        if alt {
            saved.new_loadout(false);
            saved.build = Some(b.clone());
            saved.spec = SPEC;
            saved.character = "Alt".into();
            saved.allocated = seeded(&b);
            saved.switch_to(0).unwrap();
        }
        let app = mock_app();
        app.manage(Mutex::new(App::new(dir.join("state.json"), saved, Vec::new())));
        (app, dir)
    }

    /// The next point the spec suggests, and its Client.txt line.
    fn next_point() -> (u32, String) {
        let b = build();
        let t = tree::tree();
        let plan = tree::Plan::cached(&b.specs[SPEC]).unwrap();
        let have: HashSet<u32> = seeded(&b).into_iter().collect();
        let hash = plan.order(t, &have).into_iter().find(|n| t.nodes[n].kind != "mastery" && t.log_id(*n).is_some()).unwrap();
        (hash, format!("{HEAD}Successfully allocated passive skill id: {}, name: {}", t.log_id(hash).unwrap(), t.nodes[&hash].name))
    }

    /// Entering the first zone a Guide step heads to.
    fn first_zone() -> String {
        let route = guide::route();
        let steps = guide::steps(route, &guide::Options::default());
        let to = steps.iter().filter_map(|s| s.to.clone()).find(|to| !route.is_town(to)).unwrap();
        format!("{HEAD}Generating level 2 area \"{to}\" with seed 1")
    }

    fn level_up(who: &str) -> String {
        format!("{HEAD}: {who} (Witch) is now level 5")
    }

    fn step_of(st: &App, who: &str) -> usize {
        st.saved.guide.get(who).map_or(0, |g| g.step)
    }

    #[test]
    fn another_characters_lines_are_undone_when_it_levels_up() {
        let (app, dir) = fixture("undo", false);
        let h = app.handle();
        // the player confirmed Main earlier, then the game restarted
        h.state::<AppState>().locked().playing = Some("Main".into());
        let before = h.state::<AppState>().locked().saved.allocated.clone();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone()] {
            on_log_line(h, line);
        }
        {
            let st = h.state::<AppState>();
            let st = st.locked();
            assert!(st.saved.allocated.contains(&point), "applied straight away");
            assert!(step_of(&st, "main") > 0);
        }
        on_log_line(h, &level_up("Alt"));
        let st = h.state::<AppState>();
        let st = st.locked();
        assert_eq!(st.saved.allocated, before, "Alt's point taken back off Main");
        assert_eq!(step_of(&st, "main"), 0, "and Main's guide put back");
        assert!(st.saved.guide.get("main").is_none_or(|g| g.timer.is_none()), "and its run timer");
        assert_eq!(st.paused_for(), Some("Alt"));
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_followed_characters_level_up_keeps_them() {
        let (app, dir) = fixture("keep", false);
        let h = app.handle();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone(), &level_up("Main")] {
            on_log_line(h, line);
        }
        let st = h.state::<AppState>();
        let st = st.locked();
        assert!(st.saved.allocated.contains(&point));
        assert!(step_of(&st, "main") > 0);
        assert!(st.unconfirmed.is_none());
        // confirmed: what comes next applies without being kept to undo
        drop(st);
        on_log_line(h, &first_zone());
        assert!(h.state::<AppState>().locked().unconfirmed.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_lines_move_to_the_other_characters_loadout() {
        let (app, dir) = fixture("move", true);
        let h = app.handle();
        let before = h.state::<AppState>().locked().saved.allocated.clone();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone(), &level_up("Alt")] {
            on_log_line(h, line);
        }
        let st = h.state::<AppState>();
        let st = st.locked();
        assert_eq!(st.saved.character, "Alt", "followed there");
        assert!(st.saved.allocated.contains(&point), "with the point Alt took");
        assert!(step_of(&st, "alt") > 0, "and Alt's guide moved on");
        assert_eq!(st.saved.tracked("Main").unwrap().allocated, before, "Main as it was");
        assert_eq!(step_of(&st, "main"), 0);
        assert_eq!(st.paused_for(), None);
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_of_loadout_by_hand_keeps_what_the_log_did() {
        let (app, dir) = fixture("by-hand", false);
        let h = app.handle();
        let (point, take) = next_point();
        on_log_line(h, &take);
        // the player picked another spec: the snapshot was for the old one
        h.state::<AppState>().locked().epoch += 1;
        on_log_line(h, &level_up("Alt"));
        assert!(h.state::<AppState>().locked().saved.allocated.contains(&point));
        let _ = std::fs::remove_dir_all(dir);
    }
}
