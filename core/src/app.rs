// The app's state and everything it does with it, apart from drawing windows. The shell
// implements `Host`: it hands over the state, hears what changed (`Event`) and opens the
// Main window. Nothing here knows which UI toolkit draws the result.
use crate::locks::Locked;
use crate::{changelog, clientlog, gamewin, gems, guide, i18n, items, keys, levels, pob, poeapi, prices, share, splits, store, tree};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, sync::Mutex, time::Duration};

pub struct App {
    /// the last Gem swap worked out and what it was worked out from: the Gems views ask on
    /// every redraw, and it changes only with the Build, spec, Skill set pick or level
    swap_cache: Mutex<Option<(SwapKey, Option<GemSwap>)>>,
    pub path: PathBuf,
    pub saved: store::Saved,
    /// a build loaded in the Build section but not saved yet, with what was pasted
    pub pending: Option<(String, pob::Build)>,
    /// the Client.txt being followed, if one was found
    pub watching: Option<PathBuf>,
    /// the character the last level-up line named
    pub playing: Option<String>,
    /// what the last Re-sync did, shown until the next tick
    pub synced: Option<String>,
    /// the game window's frame while PoE is frontmost
    pub frame: Option<gamewin::Frame>,
    /// where the Corner panel was (logical) when the player started dragging it
    pub drag_from: Option<(f64, f64)>,
    /// nodes clicked for refund in the game. The log says nothing on Apply or Cancel,
    /// so they stay Allocated until an import on the next area change settles them.
    pub refunding: Vec<u32>,
    /// that import failed (or there's no account): wait for a Re-sync instead
    pub refund_unchecked: bool,
    /// the `epoch` a refund-settling import is running for, so area changes don't stack them
    pub refund_job: Option<u64>,
    /// bumps whenever the active Loadout, its Character or its Tree spec changes, so an import
    /// that started before lands nowhere instead of on the wrong Loadout
    pub epoch: u64,
    /// the `epoch` the Build section's editor opened at: a Save after the game log switched
    /// Loadouts under it would write the draft onto the other one
    pub editor_epoch: Option<u64>,
    /// numbers each gems import, so only the latest one clears `gems.busy`
    pub gems_job: u64,
    /// a downloaded update's version, waiting for a restart
    pub update_ready: Option<String>,
    /// the version of a newer release found while the app runs, not downloaded until the
    /// player asks (the shell keeps what it needs to install it)
    pub update_offer: Option<String>,
    /// what's new since the version the player last ran, until they close the pop-up
    pub whats_new: Vec<changelog::Entry>,
    /// the Character's socketed gems from the last items import
    pub gems: Gems,
    /// the area the player is in and its level, from the log
    pub area: Option<(String, u32)>,
    /// this season's softcore league, for Trade links before a Character's league is known
    pub season_league: Option<String>,
    /// that league is being learned or known; a failed lookup clears it to try again
    pub season_tried: bool,
    /// seconds since 1970 when the log last moved the run timer (this session only)
    pub timer_wall: Option<u64>,
    /// poe.ninja prices, fetched when the player presses Check prices
    pub prices: Prices,
    /// what the log changed while it hadn't said who is playing, so it can be undone when
    /// that turns out to be another Character
    pub unconfirmed: Option<Unconfirmed>,
}

/// The followed Character as it was when the log began changing it without having named who
/// is playing (the game or the app just started), and the lines that changed it since. A
/// level-up line settles it: the followed Character's keeps the changes; another's undoes
/// them and, when that Character has a Loadout, plays the lines again there.
pub struct Unconfirmed {
    /// the `epoch` it was taken at: once the player changes Loadout or spec it no longer applies
    epoch: u64,
    allocated: Vec<u32>,
    refunding: Vec<u32>,
    /// the Character's Leveling guide progress; None when it had none
    guide: Option<store::GuideProgress>,
    best_acts: Vec<Option<u64>>,
    best_run: Vec<Option<u64>>,
    lines: Vec<String>,
    /// a passive changed since the profile last said what the followed Character's tree holds
    passives: bool,
}

/// The most lines kept for replaying on another Character: a long session's worth.
const UNCONFIRMED_LINES: usize = 5000;

/// The last price check, for the league Trade links search.
#[derive(Default)]
pub struct Prices {
    pub table: Option<prices::Table>,
    pub busy: bool,
    /// the league of the last check, and why it failed
    pub error: Option<(String, String)>,
}

/// What the Items and Gems sections show about prices.
#[derive(Serialize, Clone)]
pub struct PricesView {
    /// SSF and no league known yet have none
    pub can: bool,
    pub busy: bool,
    /// seconds since 1970 of the prices shown; None before a check for this league
    pub at: Option<u64>,
    /// chaos per divine
    pub divine: Option<f64>,
    pub error: Option<String>,
    /// fewer listings than this and a price is a guess
    pub few: u32,
}

/// Checks again at most this often: poe.ninja updates its prices about hourly.
const PRICES_EVERY: u64 = 5 * 60;

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The last items import from pathofexile.com, and when it can run again.
#[derive(Default)]
pub struct Gems {
    pub owned: Option<Vec<poeapi::OwnedGem>>,
    /// fire, cold, lightning, chaos from the worn gear, as of `at`
    pub resists: Option<[i32; 4]>,
    /// seconds since 1970 when `owned` was imported
    pub at: Option<u64>,
    /// why the last import failed
    pub error: Option<String>,
    pub busy: bool,
    pub tried: Option<std::time::Instant>,
}

/// Imports at most this often, unless the player asked (Save, Re-sync): get-items allows
/// 90 requests per 30 minutes per IP.
const GEMS_EVERY: Duration = Duration::from_secs(60);

impl App {
    pub fn new(path: PathBuf, saved: store::Saved, whats_new: Vec<changelog::Entry>) -> App {
        App {
            swap_cache: Mutex::new(None),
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
                best_run: s.best_run.clone(),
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
        s.best_run = u.best_run;
        self.refunding = u.refunding;
        self.timer_wall = None;
        Some(u.lines)
    }

    /// Changes the followed Character's Leveling guide progress for something that isn't the
    /// play of whoever the log hasn't named yet: the player's own choice, or the game starting.
    /// Undoing that play keeps it, so it goes in both.
    fn edit_guide(&mut self, edit: impl Fn(&mut store::GuideProgress)) {
        edit(self.saved.guide_mut());
        if let Some(u) = self.unconfirmed.as_mut().filter(|u| u.epoch == self.epoch) {
            edit(u.guide.get_or_insert_with(Default::default));
        }
    }

    /// Ticking pauses while the log shows a different character playing.
    pub fn paused_for(&self) -> Option<&str> {
        let playing = self.playing.as_deref()?;
        let chosen = self.saved.character.as_str();
        (!chosen.is_empty() && !playing.eq_ignore_ascii_case(chosen)).then_some(playing)
    }

    /// A picked file that's gone (game moved, drive unplugged) counts as not found,
    /// so the log follower waits for it instead of spinning.
    pub fn log_path(&self) -> Option<PathBuf> {
        self.saved.log_path.clone().or_else(clientlog::find).filter(|p| p.is_file())
    }
}

pub type AppState = Mutex<App>;

/// What changed, so the windows can catch up.
#[derive(Clone)]
pub enum Event {
    /// the Gems section and the Gem panel fetch their views again
    Gems,
    /// the Items section fetches its view again
    Items,
    /// the Guide section and the Guide panel fetch their views again
    Guide,
    /// the points changed: the Corner panel draws this view, the Main window fetches its own
    Plan(Option<tree::PanelView>),
    /// the Loadouts list changed
    Loadouts(Vec<store::LoadoutEntry>),
    /// new key binds, saved: listen for them now
    Binds(keys::Binds),
    /// the Language changed to this tag (the tray follows; the views come again after). Sent
    /// with the state free, so the shell may lock it to translate the tray.
    Language(String),
    /// a Re-sync worked (or stopped): what to say in the Main window
    Resynced(String),
    ResyncError(ResyncError),
}

/// The app shell: the windows, tray and OS around the state.
pub trait Host: Clone + Send + Sync + 'static {
    fn state(&self) -> &AppState;
    /// Tells the windows. It's called with the state held (except `Event::Language`), so it
    /// mustn't lock the state for any other event.
    fn emit(&self, event: Event);
    /// Shows the Main window, at `section` when given. May be called from any thread.
    fn open_main(&self, section: Option<&'static str>);
}

#[derive(Serialize, Clone)]
pub struct SpecChoice {
    pub title: String,
    pub points: usize,
    /// the spec's Ascendancy and its point count; None when it has none
    pub ascendancy: Option<String>,
    pub asc_points: usize,
}

#[derive(Serialize)]
pub struct Loaded {
    pub specs: Vec<SpecChoice>,
    /// the spec the build was saved on in Path of Building
    pub active: usize,
}

#[derive(Serialize, Clone)]
pub struct Setup {
    /// the Loadout's name; empty for a new one
    pub name: String,
    /// the Characters the app already tracks points for (lowercased), so the Build
    /// section can offer to keep them
    pub known: Vec<String>,
    pub input: String,
    pub account: String,
    pub character: String,
    pub spec: usize,
    pub taken: usize,
    /// Ascendancy points taken
    pub asc_taken: usize,
    /// how many Next points the panel shows
    pub points: usize,
    /// the Run timer counts and shows (Settings)
    pub run_timer: bool,
    /// a level that reaches a later Tree spec switches to it by itself (Settings), not asks
    pub spec_auto: bool,
    pub specs: Vec<SpecChoice>,
    pub tree_version: String,
    /// the Client.txt being followed; None when none was found
    pub log_path: Option<String>,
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

/// Imports the Character's gems in the background. `asked` (Save, Re-sync) skips the
/// throttle; area changes and opening the Gems section don't.
pub fn import_gems<H: Host>(handle: &H, asked: bool) {
    let job = {
        let mut st = handle.state().locked();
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
    handle.emit(Event::Gems);
    let app = handle.clone();
    std::thread::spawn(move || {
        let got = poeapi::items(&account, &character);
        let mut st = app.state().locked();
        // the Character changed while importing: this answer is someone else's. A newer
        // import (after a Loadout switch) owns `busy`; the windows still hear it ended.
        let latest = st.gems_job == job;
        if latest {
            st.gems.busy = false;
        }
        if !latest || st.saved.character != character || st.saved.account != account {
            drop(st);
            app.emit(Event::Gems);
            return;
        }
        match got {
            Ok(poeapi::Imported { gems: owned, level, league, resists }) => {
                if let Some(league) = league.filter(|l| *l != st.saved.league) {
                    st.saved.league = league;
                    store::save_later(&st.path, &st.saved);
                    app.emit(Event::Items);
                }
                if level.is_some() && st.saved.guide_progress().level != level {
                    st.saved.guide_mut().level = level;
                    store::save_later(&st.path, &st.saved);
                }
                st.gems.owned = Some(owned);
                st.gems.resists = Some(resists);
                st.gems.at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                st.gems.error = None;
            }
            Err(e) => st.gems.error = Some(e),
        }
        drop(st);
        app.emit(Event::Gems);
        // gems now socketed, and the Character's level
        app.emit(Event::Guide);
    });
}

/// What the Gems section (and later the Gem panel) shows.
#[derive(Serialize, Clone)]
pub struct GemsView {
    pub skill_sets: Vec<String>,
    pub skill_set: Option<usize>,
    pub chosen: Option<gems::Chosen>,
    pub spec: String,
    pub character: String,
    /// None until an import has worked
    pub comparison: Option<gems::Comparison>,
    /// the Skill set alone, when there's nothing to compare against
    pub groups: Vec<gems::GroupRow>,
    pub as_of: Option<u64>,
    pub busy: bool,
    /// why gems can't be compared (no account, private profile…)
    pub notice: Option<String>,
    pub prices: PricesView,
    /// the gems that change at the next Tree spec's level, when it's near
    pub swap: Option<GemSwap>,
}

pub fn gems_view_of(app: &App) -> Option<GemsView> {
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
        swap: gem_swap(app),
    })
}

/// How the gems change at the next Tree spec's level, shown from a few levels before it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct GemSwap {
    pub level: u32,
    pub spec: String,
    /// gems the next spec's Skill set has that this one doesn't, and the other way round
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

/// The levels before a spec's that its gem swap shows from.
const SWAP_AHEAD: u32 = 3;

/// What a Gem swap is worked out from: the Loadout's epoch (a new Build or spec bumps it), the
/// spec, the Skill set pick and the level, and the Build's shape (its Skill sets come in late
/// for builds saved before they were kept).
type SwapKey = (u64, usize, Option<usize>, Option<u32>, usize, usize);

fn gem_swap(app: &App) -> Option<GemSwap> {
    let s = &app.saved;
    let shape = s.build.as_ref().map_or((0, 0), |b| (b.specs.len(), b.skill_sets.len()));
    let key: SwapKey = (app.epoch, s.spec, s.skill_set, s.guide_level(), shape.0, shape.1);
    let mut cache = app.swap_cache.locked();
    if let Some((_, swap)) = cache.as_ref().filter(|(k, _)| *k == key) {
        return swap.clone();
    }
    let swap = work_out_swap(app);
    *cache = Some((key, swap.clone()));
    swap
}

fn work_out_swap(app: &App) -> Option<GemSwap> {
    let s = &app.saved;
    let build = s.build.as_ref()?;
    let level = s.guide_level()?;
    // the Skill set the player picked by hand stays theirs
    let (now, gems::Chosen::Paired) = gems::choose(build, s.spec, s.skill_set)? else { return None };
    let (next, at) = levels::next_spec(build, s.spec)?;
    if level + SWAP_AHEAD < at {
        return None;
    }
    let then = gems::paired(build, next).filter(|then| *then != now)?;
    // each Skill set's gems once, by name and kind, without copying them
    let names = |i: usize| {
        let mut seen = HashSet::new();
        build.skill_sets[i].groups.iter().filter(|g| g.enabled && !g.granted).flat_map(|g| &g.gems).filter(|g| g.enabled && seen.insert((g.name.as_str(), g.support))).map(|g| (g.name.as_str(), g.support)).collect::<Vec<_>>()
    };
    let (a, b) = (names(now), names(then));
    let (in_a, in_b): (HashSet<_>, HashSet<_>) = (a.iter().copied().collect(), b.iter().copied().collect());
    let shown = |(name, support): &(&str, bool)| if *support { format!("{name} Support") } else { name.to_string() };
    let add: Vec<String> = b.iter().filter(|g| !in_a.contains(*g)).map(shown).collect();
    let remove: Vec<String> = a.iter().filter(|g| !in_b.contains(*g)).map(shown).collect();
    (!add.is_empty() || !remove.is_empty()).then(|| GemSwap { level: at, spec: build.specs[next].title.clone(), add, remove })
}

/// The league Trade links and prices are for: the Character's, else this season's.
pub fn trade_league(app: &App) -> String {
    if app.saved.league.is_empty() { app.season_league.clone().unwrap_or_default() } else { app.saved.league.clone() }
}

/// The checked prices, when they're for the league shown.
fn prices_for(app: &App) -> Option<&prices::Table> {
    app.prices.table.as_ref().filter(|t| t.league == trade_league(app))
}

pub fn prices_view(app: &App) -> PricesView {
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
pub fn check_prices<H: Host>(app: &H) {
    let mut st = app.state().locked();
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
    app.emit(Event::Items);
    app.emit(Event::Gems);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = prices::fetch(&league, now_secs());
        let mut st = app.state().locked();
        st.prices.busy = false;
        match result {
            Ok(table) => st.prices.table = Some(table),
            Err(e) => st.prices.error = Some((league, e)),
        }
        drop(st);
        app.emit(Event::Items);
        app.emit(Event::Gems);
    });
}

/// The player's Skill set pick; None follows the Tree spec again.
pub fn set_skill_set<H: Host>(app: &H, skill_set: Option<usize>) -> Result<(), String> {
    let mut st = app.state().locked();
    st.saved.skill_set = skill_set;
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Gems);
    Ok(())
}

/// What the Items section shows.
#[derive(Serialize, Clone)]
pub struct ItemsView {
    pub item_sets: Vec<String>,
    pub item_set: Option<usize>,
    pub chosen: Option<gems::Chosen>,
    pub spec: String,
    /// the league Trade links search; empty until one is known
    pub league: String,
    pub groups: items::Groups,
    pub notice: Option<String>,
    pub prices: PricesView,
}

pub fn items_view_of(app: &App) -> Option<ItemsView> {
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

/// The Items section opened: without a Character's league, learn this season's once, for Trade links.
pub fn refresh_items<H: Host>(app: &H) {
    let mut st = app.state().locked();
    if !st.saved.league.is_empty() || st.season_tried {
        return;
    }
    st.season_tried = true;
    drop(st);
    let app = app.clone();
    std::thread::spawn(move || {
        let league = poeapi::season_league();
        let mut st = app.state().locked();
        // offline or the site down: the next time the Items section opens asks again
        let Some(league) = league else {
            st.season_tried = false;
            return;
        };
        st.season_league = Some(league);
        drop(st);
        app.emit(Event::Items);
    });
}

/// The player's Item set pick; None follows the Tree spec again.
pub fn set_item_set<H: Host>(app: &H, item_set: Option<usize>) -> Result<(), String> {
    let mut st = app.state().locked();
    st.saved.item_set = item_set;
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Items);
    Ok(())
}

/// Builds saved before v0.6 kept only their trees: read the pasted build again for its
/// Skill sets (and the raw spec titles that pair with them).
pub fn upgrade_build<H: Host>(handle: H) {
    let input = {
        let st = handle.state().locked();
        match &st.saved.build {
            Some(b) if (b.skill_sets.is_empty() || !b.has_items) && !st.saved.input.is_empty() => st.saved.input.clone(),
            _ => return,
        }
    };
    std::thread::spawn(move || {
        let Ok(fresh) = pob::code_from_input(&input).and_then(|c| pob::decode(&c)) else { return };
        let mut st = handle.state().locked();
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
        store::save_later(&st.path, &st.saved);
        drop(st);
        handle.emit(Event::Gems);
        handle.emit(Event::Items);
    });
}

/// the most Next points the Settings section lets the panel number
pub const MAX_POINTS: usize = 15;

pub fn spec_choices(build: &pob::Build) -> Vec<SpecChoice> {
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

pub fn panel_view_of(app: &App) -> Option<tree::PanelView> {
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
    view.spec_offer = spec_offer(app).filter(|_| saved.spec_switch == store::SpecSwitch::Ask);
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
pub fn on_log_line<H: Host>(handle: &H, line: &str) {
    let mut guard = handle.state().locked();
    apply_line(handle, &mut guard, line);
}

fn apply_line<H: Host>(handle: &H, app: &mut App, line: &str) {
    let Some(event) = clientlog::parse(line) else { return };
    let t = tree::tree();
    let changed = match event {
        clientlog::Event::LevelUp { character, level } => {
            // a Loadout linked to no Character follows whoever plays, unless that Character
            // has a Loadout of its own
            let unlinked = app.saved.character.is_empty() && app.saved.latest_for(&character).is_none();
            let followed = unlinked || character.eq_ignore_ascii_case(&app.saved.character);
            let mut undone = None;
            if followed {
                // it was the followed Character all along: what the log did stands
                app.unconfirmed = None;
            } else {
                // someone else was playing: what the log did since the game started wasn't the
                // followed Character's
                undone = app.undo_unconfirmed();
                if undone.is_some() {
                    store::save_later(&app.path, &app.saved);
                    handle.emit(Event::Guide);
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
            if followed || character.eq_ignore_ascii_case(&app.saved.character) {
                app.saved.guide_mut().level = Some(level);
                store::save_later(&app.path, &app.saved);
                handle.emit(Event::Guide);
                // a later Tree spec's level: switch to it when the player said so in Settings
                if app.saved.spec_switch == store::SpecSwitch::Auto {
                    if let Some(to) = spec_offer(app).map(|o| o.spec) {
                        let _ = switch_spec(handle, app, to);
                        let title = app.saved.build.as_ref().and_then(|b| b.specs.get(to)).map(|s| s.title.clone()).unwrap_or_default();
                        app.synced = Some(i18n::tr("msg.specReached", &[("spec", &title), ("level", &level)]));
                        changed = true;
                    }
                }
                // the Gem panel's swap preview counts down to the next spec's level
                handle.emit(Event::Gems);
            }
            changed |= app.playing.as_deref() != Some(character.as_str());
            app.playing = Some(character);
            changed
        }
        // the game started: whoever plays now is anyone's guess until a level-up says
        clientlog::Event::Opened => {
            app.edit_guide(|g| {
                if let Some(timer) = g.timer.as_mut() {
                    timer.last = None;
                }
            });
            // kept even if the app closes before the next area: the time between is a break
            store::save_later(&app.path, &app.saved);
            let was_paused = app.paused_for().is_some();
            app.playing = None;
            was_paused
        }
        _ if app.paused_for().is_some() => false,
        // the log names everyone who dies in the player's area: only the followed Character's count
        clientlog::Event::Slain { character } => {
            let ours = if app.saved.character.is_empty() { app.playing.as_deref() == Some(character.as_str()) } else { character.eq_ignore_ascii_case(&app.saved.character) };
            if ours {
                let route = guide::route();
                let progress = app.saved.guide_progress();
                let act = app.area.as_ref().and_then(|(a, _)| guide::timer_act(route, a)).map(|a| a.min(10)).or_else(|| guide::steps(route, &progress.options).get(progress.step).map(|s| s.act)).unwrap_or(10);
                let deaths = &mut app.saved.guide_mut().deaths;
                if deaths.len() <= act as usize {
                    deaths.resize(act as usize + 1, 0);
                }
                deaths[act as usize] += 1;
                store::save_later(&app.path, &app.saved);
                handle.emit(Event::Guide);
            }
            false
        }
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
                for &a in &finished {
                    let took = timer.as_ref().and_then(|t| t.act_time(a));
                    let best = &mut app.saved.best_acts;
                    if best.len() <= a as usize {
                        best.resize(a as usize + 1, None);
                    }
                    if let Some(took) = took.filter(|t| best[a as usize].is_none_or(|b| *t < b)) {
                        best[a as usize] = Some(took);
                    }
                }
                if let Some(t) = timer.as_ref().filter(|_| finished.contains(&splits::LAST_ACT)) {
                    splits::update_best(&mut app.saved.best_run, t);
                }
                app.saved.guide_mut().timer = timer;
                app.timer_wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                store::save_later(&app.path, &app.saved);
            }
            // a Trial of Ascendancy's area: the trial counts as done (the player can untick it)
            if guide::trials(guide::route()).iter().any(|t| t.area == area) && !app.saved.guide_progress().trials.contains(&area) {
                app.saved.guide_mut().trials.push(area.clone());
                store::save_later(&app.path, &app.saved);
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
                store::save_later(&app.path, &app.saved);
            }
            // the new area's level, even when the step stays
            handle.emit(Event::Guide);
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
        store::save_later(&app.path, &app.saved);
        emit_plan(handle, panel_view_of(app));
    }
}

/// Imports the Character from pathofexile.com to learn which pending refunds (`sent`)
/// were applied. When it can't, the refunds wait for a Re-sync. `epoch` is the Loadout's
/// when it started: if another became active since, the answer isn't its.
fn settle_refunds<H: Host>(handle: &H, (account, character, spec): (String, String, pob::Spec), epoch: u64, sent: Vec<u32>) {
    let app = handle.clone();
    std::thread::spawn(move || {
        let imported = import_allocated(&account, &character, &spec);
        let mut st = app.state().locked();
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
                store::save_later(&st.path, &st.saved);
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

/// Sends every view again, so text Rust wrote into them follows a new Language.
pub fn refresh_views<H: Host>(app: &H) {
    let view = panel_view_of(&app.state().locked());
    emit_plan(app, view);
    for event in [Event::Gems, Event::Items, Event::Guide] {
        app.emit(event);
    }
}

/// Tells the windows the points changed: the Corner panel draws the view it's sent, and the
/// Main window fetches what it shows. The Gem and Guide panels have events of their own.
pub fn emit_plan<H: Host>(handle: &H, view: Option<tree::PanelView>) {
    handle.emit(Event::Plan(view));
}

/// How often to look for a different usual Client log while following one.
const FIND_LOG_EVERY: Duration = Duration::from_secs(15);

/// Follows Client.txt for the app's lifetime, switching files when the player picks another.
pub fn follow_log<H: Host>(handle: H) {
    loop {
        // the search reads the disk: not while holding the state
        let picked = handle.state().locked().saved.log_path.clone();
        let path = picked.or_else(clientlog::find).filter(|p| p.is_file());
        {
            let mut app = handle.state().locked();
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
        // looking through the usual places reads Steam's and Epic's files: not twice a second
        let mut looked = std::time::Instant::now();
        clientlog::follow(
            &path,
            |line| on_log_line(&handle, line),
            || {
                // switch when the player picks another file, or, when they haven't picked
                // one, when the game starts writing a different usual log
                let picked = handle.state().locked().saved.log_path.clone();
                let still = match picked {
                    Some(p) => p == watched,
                    None if looked.elapsed() >= FIND_LOG_EVERY => {
                        looked = std::time::Instant::now();
                        clientlog::find().is_none_or(|p| p == watched)
                    }
                    None => true,
                };
                still && watched.is_file()
            },
        );
    }
}

/// Reads a pasted build (a code or a pobb.in / pastebin link) into the editor. Blocks on the
/// network for links, so call it off the UI thread.
pub fn load_build<H: Host>(app: &H, input: String) -> Result<Loaded, String> {
    let build = pob::decode(&pob::code_from_input(&input)?)?;
    let loaded = Loaded { specs: spec_choices(&build), active: build.active };
    app.state().locked().pending = Some((input, build));
    Ok(loaded)
}

/// The spec's points in the order the panel will suggest them.
pub fn spec_order(app: &App, spec: usize) -> Result<Vec<String>, String> {
    let build = app.pending.as_ref().map(|(_, b)| b).or(app.saved.build.as_ref()).ok_or_else(|| i18n::tr("msg.noBuild", &[]))?;
    let plan = tree::Plan::cached(build.specs.get(spec).ok_or_else(|| i18n::tr("msg.noSuchSpec", &[]))?)?;
    let t = tree::tree();
    Ok(plan.order(t, &HashSet::new()).iter().filter_map(|id| t.nodes.get(id)).map(|n| n.name.clone()).collect())
}

pub fn current_setup_of(app: &App) -> Setup {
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
        spec_auto: saved.spec_switch == store::SpecSwitch::Auto,
        specs: saved.build.as_ref().map(spec_choices).unwrap_or_default(),
        tree_version: tree::tree().version.clone(),
        log_path: app.watching.clone().or_else(|| app.log_path()).map(|p| p.display().to_string()),
    }
}

/// Saves new key binds and listens for them at once; None puts back the defaults.
pub fn set_binds<H: Host>(app: &H, binds: Option<keys::Binds>) -> Result<keys::Binds, String> {
    let binds = binds.unwrap_or_default();
    binds.check()?;
    let mut guard = app.state().locked();
    guard.saved.binds = binds.clone();
    store::save(&guard.path, &guard.saved)?;
    app.emit(Event::Binds(binds.clone()));
    Ok(binds)
}

/// The Client.txt the player picked, when it isn't in a usual install folder.
pub fn set_log_path<H: Host>(app: &H, path: PathBuf) -> Result<String, String> {
    let mut guard = app.state().locked();
    guard.saved.log_path = Some(path.clone());
    store::save(&guard.path, &guard.saved)?;
    Ok(path.display().to_string())
}

pub const CLASSES: [&str; 7] = ["Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow"];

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

fn switched_under() -> String {
    i18n::tr("msg.switchedUnder", &[])
}

/// What the Build section's editor sends on Save.
#[derive(Deserialize)]
pub struct SaveSetup {
    pub name: String,
    pub create: bool,
    pub keep: bool,
    pub spec: usize,
    pub account: String,
    pub character: String,
    pub taken: Option<usize>,
    pub asc_taken: Option<usize>,
}

/// Saves the setup. With `taken` the Seed is the first points in order (and the first
/// `asc_taken` Ascendancy points); without, it's imported from pathofexile.com, so this
/// blocks on the network: call it off the UI thread.
pub fn save_setup<H: Host>(app: &H, form: SaveSetup) -> Result<(), String> {
    let SaveSetup { name, create, keep, spec, account, character, taken, asc_taken } = form;
    let (account, character) = (account.trim().to_string(), character.trim().to_string());
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(i18n::tr("build.nameIt", &[]));
    }
    let (chosen, kept, tracked, epoch) = {
        let st = app.state().locked();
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
        (None, None) => import_allocated(&account, &character, &chosen)
            .map_err(|e| if poeapi::is_private(&e) { e } else { i18n::tr("msg.orByHand", &[("error", &e)]) })?,
    };
    let mut guard = app.state().locked();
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
    } else {
        // the Loadout may be changing Character: the one it had keeps the points it has now
        st.saved.stash();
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
    loadouts_changed(app, st)?;
    emit_plan(app, panel_view_of(st));
    drop(guard);
    app.emit(Event::Items);
    app.emit(Event::Guide);
    app.emit(Event::Gems);
    import_gems(app, true);
    Ok(())
}

/// How many Next points the panel numbers: saved as soon as the player changes it.
pub fn set_points<H: Host>(app: &H, points: usize) -> Result<usize, String> {
    let mut guard = app.state().locked();
    let st = &mut *guard;
    st.saved.points = points.clamp(1, MAX_POINTS);
    store::save(&st.path, &st.saved)?;
    emit_plan(app, panel_view_of(st));
    Ok(st.saved.points)
}

/// The Settings Run timer switch. Off, the timer stops counting and leaves the Guide section
/// and the Guide panel until it's turned on again; the times so far are kept. Back on, it
/// starts counting at the next area change, so the time it was off isn't counted.
/// A later Tree spec the followed Character's level has reached, unless the player said Not now
/// to it.
pub fn spec_offer(app: &App) -> Option<levels::SpecOffer> {
    let s = &app.saved;
    let build = s.build.as_ref()?;
    let level = s.guide_level()?;
    let spec = levels::reached(build, s.spec, level)?;
    let title = build.specs[spec].title.clone();
    let declined = s.guide.get(&s.character.to_lowercase()).is_some_and(|g| g.declined_specs.contains(&title));
    (!declined).then_some(levels::SpecOffer { spec, title, level })
}

/// Switch: follows the offered Tree spec.
pub fn accept_spec_offer<H: Host>(app: &H) -> Result<(), String> {
    let mut st = app.state().locked();
    let Some(offer) = spec_offer(&st) else { return Ok(()) };
    switch_spec(app, &mut st, offer.spec)
}

/// Not now: the offer goes, and that spec isn't offered again for this Character.
pub fn decline_spec_offer<H: Host>(app: &H) -> Result<(), String> {
    let mut st = app.state().locked();
    let Some(offer) = spec_offer(&st) else { return Ok(()) };
    st.edit_guide(|g| g.declined_specs.push(offer.title.clone()));
    store::save(&st.path, &st.saved)?;
    emit_plan(app, panel_view_of(&st));
    Ok(())
}

/// Settings: a level that reaches a later Tree spec switches to it by itself (`auto`), or asks.
pub fn set_spec_auto<H: Host>(app: &H, auto: bool) -> Result<bool, String> {
    let mut st = app.state().locked();
    st.saved.spec_switch = if auto { store::SpecSwitch::Auto } else { store::SpecSwitch::Ask };
    store::save(&st.path, &st.saved)?;
    emit_plan(app, panel_view_of(&st));
    Ok(auto)
}

/// Ticks or unticks a Trial of Ascendancy by hand.
pub fn guide_trial<H: Host>(app: &H, area: &str, done: bool) -> Result<(), String> {
    let mut st = app.state().locked();
    st.edit_guide(|g| {
        g.trials.retain(|t| t != area);
        if done {
            g.trials.push(area.to_string());
        }
    });
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(())
}

/// Ticks or unticks an After the campaign item by hand.
pub fn guide_after<H: Host>(app: &H, id: &str, done: bool) -> Result<(), String> {
    let mut st = app.state().locked();
    st.edit_guide(|g| {
        g.after_done.retain(|t| t != id);
        if done {
            g.after_done.push(id.to_string());
        }
    });
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(())
}

/// The act splits as a LiveSplit splits file; None before any act has a time.
pub fn splits_file(app: &App) -> Option<String> {
    let s = &app.saved;
    s.best_acts.iter().any(Option::is_some).then(|| splits::lss(&s.best_run, &s.best_acts, &i18n::tr("splits.category", &[]), |a| i18n::tr("splits.act", &[("act", &a)])))
}

/// Loadout `index` as a code to copy: its Build input, picks, Character, points and Guide progress.
pub fn loadout_code<H: Host>(app: &H, index: usize) -> Result<String, String> {
    let mut st = app.state().locked();
    st.saved.stash();
    let s = &st.saved;
    let l = s.loadouts.get(index).ok_or_else(|| i18n::tr("msg.noSuchLoadout", &[]))?;
    let key = l.character.to_lowercase();
    let (allocated, league) = if l.character.is_empty() {
        (l.allocated.clone(), l.league.clone())
    } else {
        s.characters.get(&key).map(|c| (c.allocated.clone(), c.league.clone())).unwrap_or_default()
    };
    Ok(share::encode(&share::Shared {
        name: store::loadout_name(l),
        input: l.input.clone(),
        spec: l.spec,
        skill_set: l.skill_set,
        item_set: l.item_set,
        character: l.character.clone(),
        account: l.account.clone(),
        allocated,
        league,
        guide: s.guide.get(&key).cloned(),
    }))
}

/// Adds a Loadout from a code. Its Character's points and Guide progress come with it only when
/// this app has none for that Character: what's here is never overwritten. Fetches a linked
/// Build, so call it off the UI thread. Gives the new Loadout's name.
pub fn import_loadout_code<H: Host>(app: &H, code: &str) -> Result<String, String> {
    let shared = share::decode(code)?;
    let build = if shared.input.trim().is_empty() { None } else { Some(pob::decode(&pob::code_from_input(&shared.input)?)?) };
    let mut st = app.state().locked();
    st.saved.stash();
    let s = &mut st.saved;
    let spec = build.as_ref().map_or(0, |b| shared.spec.min(b.specs.len().saturating_sub(1)));
    let mut l = store::Loadout {
        name: shared.name.clone(),
        input: shared.input.clone(),
        build,
        spec,
        skill_set: shared.skill_set,
        item_set: shared.item_set,
        character: shared.character.clone(),
        account: shared.account.clone(),
        ..store::Loadout::default()
    };
    let key = shared.character.to_lowercase();
    if shared.character.is_empty() {
        l.allocated = shared.allocated.clone();
        l.league = shared.league.clone();
    } else {
        if s.tracked(&shared.character).is_none() {
            s.characters.insert(key.clone(), store::CharacterState { allocated: shared.allocated.clone(), league: shared.league.clone() });
        }
        if let Some(g) = shared.guide.filter(|_| !s.guide.contains_key(&key)) {
            s.guide.insert(key, g);
        }
    }
    let name = store::loadout_name(&l);
    s.loadouts.push(l);
    loadouts_changed(app, &mut st)?;
    Ok(name)
}

pub fn set_run_timer<H: Host>(app: &H, on: bool) -> Result<bool, String> {
    let mut st = app.state().locked();
    st.saved.run_timer_off = !on;
    st.edit_guide(|g| {
        if let Some(timer) = g.timer.as_mut() {
            timer.last = None;
        }
    });
    st.timer_wall = None;
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(on)
}

/// The Settings Language picker: a language's tag, or None to follow the system. Saved at once;
/// every window and the tray switch straight away.
pub fn set_language<H: Host>(app: &H, language: Option<String>) -> Result<String, String> {
    let lang = {
        let mut guard = app.state().locked();
        let st = &mut *guard;
        st.saved.language = language;
        store::save(&st.path, &st.saved)?;
        i18n::apply(st.saved.language.as_deref())
    };
    app.emit(Event::Language(lang.clone()));
    // messages Rust wrote into the panels' views come again in the new language
    refresh_views(app);
    Ok(lang)
}

/// What's new since the version the player last ran; empty once they've closed it.
pub fn whats_new(app: &App) -> Vec<changelog::Entry> {
    app.whats_new.iter().map(|e| changelog::Entry { version: e.version.clone(), changes: e.changes.clone() }).collect()
}

/// The player closed the What's new pop-up: it won't show again until the next version.
pub fn whats_new_seen<H: Host>(app: &H, version: &str) -> Result<(), String> {
    let mut st = app.state().locked();
    st.whats_new.clear();
    st.saved.seen_version = version.to_string();
    store::save(&st.path, &st.saved)
}

/// Opens a link in the player's browser. Only Trade links and pages of Cyclon's guide (the
/// Leveling guide's "Cyclon's notes"): the app opens nothing else.
pub fn open_link(url: &str) -> Result<(), String> {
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
    cmd.arg(url).spawn().map(|_| ()).map_err(|e| i18n::tr("msg.noBrowser", &[("error", &e)]))
}

/// Why a Re-sync failed; `needs_account` sends the player to type it.
#[derive(Serialize, Clone)]
pub struct ResyncError {
    pub message: String,
    pub needs_account: bool,
}

/// Re-sync character: imports again when there's an account; without one, or
/// when the import fails, opens the Main window's Build section instead.
pub fn resync<H: Host>(app: &H) {
    let job = {
        let st = app.state().locked();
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
        let has_build = app.state().locked().saved.build.is_some();
        if has_build {
            app.emit(Event::ResyncError(ResyncError { message: i18n::tr("msg.resyncNeedsAccount", &[]), needs_account: true }));
        }
        return app.open_main(Some("build"));
    };
    let app = app.clone();
    std::thread::spawn(move || match import_allocated(&account, &character, &spec) {
        Ok(allocated) => {
            let mut st = app.state().locked();
            // another Loadout became active while importing: these points aren't its
            if st.epoch != epoch {
                drop(st);
                app.emit(Event::Resynced(i18n::tr("msg.resyncStopped", &[])));
                return;
            }
            st.saved.allocated = allocated;
            st.playing = Some(character.clone());
            st.unconfirmed = None;
            st.refunding.clear();
            st.refund_unchecked = false;
            st.synced = Some(i18n::tr("msg.resyncedFrom", &[("character", &character)]));
            store::save_later(&st.path, &st.saved);
            emit_plan(&app, panel_view_of(&st));
            app.emit(Event::Resynced(i18n::tr("msg.resynced", &[("character", &character)])));
        }
        Err(e) => {
            app.emit(Event::ResyncError(ResyncError { message: i18n::tr("msg.resyncFailed", &[("error", &e)]), needs_account: false }));
            app.open_main(Some("build"));
        }
    });
}

/// The Leveling guide for the Character: every Guide step for its switches, and where it is.
#[derive(Serialize, Clone)]
pub struct GuideView {
    /// every step, or only the current one when asked for `current` (none once done)
    pub steps: Vec<guide::Step>,
    /// how many steps the whole campaign has
    pub total: usize,
    /// the current step; `total` when the campaign is done
    pub step: usize,
    pub options: guide::Options,
    pub character: String,
    /// the exile-leveling commit the route came from
    pub source: String,
    /// the acts written after Cyclon's guide, each with the page it follows
    pub cyclon: std::collections::HashMap<String, String>,
    /// the Character's level, when known
    pub level: Option<u32>,
    /// the level of the zone the player is in (None in towns and hideouts)
    pub area_level: Option<u32>,
    /// the Character levels that get full experience in that zone
    pub exp_levels: Option<(u32, u32)>,
    /// the Build has gems the guide can pick (false: no Build, or no gem the route gives)
    pub gems: bool,
    /// passive points: on the tree against what the level and the quests so far give
    pub points: Option<PointsCheck>,
    /// resistances from the worn gear with Kitava's penalty, from Act 5 on
    pub resists: Option<Resists>,
    /// the campaign's play time
    pub timer: Option<TimerView>,
    /// the Character's deaths in each act (`[a]` for act `a`)
    pub deaths: Vec<u32>,
    /// every Trial of Ascendancy, and whether it's done
    pub trials: Vec<TrialView>,
    /// After the campaign: what's left to do once Act 10 is behind
    pub after: Vec<AfterItem>,
}

#[derive(Serialize, Clone)]
pub struct TrialView {
    #[serde(flatten)]
    pub trial: guide::Trial,
    pub done: bool,
}

/// One After the campaign item. `auto`: what the app knows says it's done (the player can tick
/// any item by hand too).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AfterItem {
    pub id: &'static str,
    pub done: bool,
    pub auto: bool,
}

/// The After the campaign items, in order; "spec", "points", "resists" and "trials" can tick
/// themselves.
pub const AFTER: [&str; 6] = ["spec", "points", "resists", "trials", "lab", "maps"];

#[derive(Serialize, Clone)]
pub struct PointsCheck {
    /// main-tree points the tracker counts as allocated (masteries included)
    pub tree: usize,
    /// one per level after the first
    pub levels: u32,
    /// from quests handed in before the current step
    pub quests: u32,
}

#[derive(Serialize, Clone)]
pub struct Resists {
    /// fire, cold, lightning, chaos from the worn gear
    pub gear: [i32; 4],
    /// Kitava's penalty to every resistance at this point of the campaign
    pub penalty: i32,
    /// the penalty is the one the next Kitava fight brings (Acts 5 and 10), not yet taken
    pub upcoming: bool,
}

#[derive(Serialize, Clone)]
pub struct TimerView {
    pub played: u64,
    /// seconds since 1970 of the last area change, to keep counting from, while the game
    /// runs; None after it restarted
    pub since: Option<u64>,
    /// each finished act: (act, seconds it took, the fastest it ever took)
    pub acts: Vec<(u8, u64, Option<u64>)>,
    pub break_secs: u64,
    /// each finished act's lead (negative) or loss against the comparison, in seconds
    pub splits: Vec<(u8, i64)>,
    /// the comparison's time from the run's start to the end of the act being played
    pub goal: Option<u64>,
    /// the comparison is the Personal best (else the best time of each act, added up)
    pub vs_best_run: bool,
    /// the run was timed from the Twilight Strand, so it can be split
    pub whole: bool,
    /// there's a Personal best or an act's best time to export to LiveSplit
    pub exportable: bool,
}

/// `current`: only the current step, for the Guide panel, which shows nothing else. The
/// whole campaign is ~125 KB of JSON, sent again on every area change.
pub fn guide_view_of(st: &App, current: bool) -> GuideView {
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
    let now = now_secs();
    let (cmp, vs_best_run) = splits::comparison(&st.saved.best_run, &st.saved.best_acts);
    let timer = progress.timer.as_ref().filter(|_| !st.saved.run_timer_off).map(|t| TimerView {
        played: t.played,
        since: t.last.and(st.timer_wall).map(|wall| wall.min(now)),
        acts: (1..=10).filter_map(|a| Some((a, t.act_time(a)?, st.saved.best_acts.get(a as usize).copied().flatten()))).collect(),
        break_secs: guide::BREAK_SECS,
        splits: splits::deltas(t, &cmp),
        goal: cmp.get(t.act.min(splits::LAST_ACT) as usize).copied().flatten().filter(|_| t.act <= splits::LAST_ACT),
        vs_best_run,
        whole: t.ends.first().copied().flatten().is_some(),
        exportable: st.saved.best_acts.iter().any(Option::is_some),
    });
    let trials: Vec<TrialView> = guide::trials(route).iter().map(|t| TrialView { trial: t.clone(), done: progress.trials.contains(&t.area) }).collect();
    let after = after_items(st, &progress, points.as_ref(), &trials);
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
        deaths: progress.deaths.clone(),
        trials,
        after,
    }
}

/// The After the campaign list: each item ticked by the app's own knowledge, or by hand.
fn after_items(st: &App, progress: &store::GuideProgress, points: Option<&PointsCheck>, trials: &[TrialView]) -> Vec<AfterItem> {
    let build = st.saved.build.as_ref();
    let auto = |id: &str| -> bool {
        match id {
            // following the Build's last spec by level (its highest first level)
            "spec" => build.is_some_and(|b| {
                let last = b.specs.iter().enumerate().filter_map(|(i, s)| Some((i, levels::title_level(&s.title)?.0))).max_by_key(|(i, lo)| (*lo, *i));
                last.is_some_and(|(i, _)| i == st.saved.spec)
            }),
            "points" => points.is_some_and(|p| p.tree as u32 >= p.levels + p.quests),
            // capped with Kitava's last penalty: 75% after 60% off
            "resists" => st.gems.resists.is_some_and(|r| r[..3].iter().all(|x| x - 60 >= 75)),
            "trials" => trials.iter().filter(|t| t.trial.lab == 2).all(|t| t.done),
            _ => false,
        }
    };
    AFTER.iter().map(|id| AfterItem { id, auto: auto(id), done: auto(id) || progress.after_done.iter().any(|d| d == id) }).collect()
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
pub fn guide_jump<H: Host>(app: &H, step: usize) -> Result<(), String> {
    let mut st = app.state().locked();
    let count = guide::steps(guide::route(), &st.saved.guide_progress().options).len();
    st.edit_guide(|g| g.step = step.min(count));
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(())
}

/// The player says an act is done: the Guide moves to the next act's first step (past the
/// end after the last act). Never back: an act already behind the current step stays as it is.
pub fn guide_complete_act<H: Host>(app: &H, act: u8) -> Result<(), String> {
    let next = {
        let st = app.state().locked();
        let progress = st.saved.guide_progress();
        let steps = guide::steps(guide::route(), &progress.options);
        let next = steps.iter().position(|s| s.act > act).unwrap_or(steps.len());
        if next <= progress.step {
            return Ok(());
        }
        next
    };
    guide_jump(app, next)
}

/// New route switches. The guide keeps its place by the area the current step heads to,
/// since the switches add or remove steps before it.
pub fn guide_options<H: Host>(app: &H, options: guide::Options) -> Result<(), String> {
    let mut st = app.state().locked();
    let old = st.saved.guide_progress();
    let route = guide::route();
    let (before, after) = (guide::steps(route, &old.options), guide::steps(route, &options));
    st.edit_guide(|g| {
        g.step = guide::same_place(&before, g.step, &after);
        g.options = options.clone();
    });
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(())
}

/// Starts the Character's run timer over: it begins again at the next area change.
pub fn guide_timer_reset<H: Host>(app: &H) -> Result<(), String> {
    let mut st = app.state().locked();
    st.edit_guide(|g| g.timer = None);
    st.timer_wall = None;
    store::save(&st.path, &st.saved)?;
    drop(st);
    app.emit(Event::Guide);
    Ok(())
}

/// The Tree section: everything about the current Tree spec, away from the game.
#[derive(Serialize, Clone)]
pub struct BuildView {
    pub view: tree::PanelView,
    pub points: Vec<tree::ListedPoint>,
    /// the Ascendancy's points, listed apart; empty when the spec has none
    pub asc_points: Vec<tree::ListedPoint>,
    pub specs: Vec<SpecChoice>,
    pub spec: usize,
    pub character: String,
    /// the spec's class (GGG's order: 0 Scion … 6 Shadow), for the build banner's fallback portrait
    pub class_id: u32,
    /// the Character's level as the Client log last told it; None before the log has said
    pub level: Option<u32>,
}

pub fn build_view_of(app: &App) -> Option<BuildView> {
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
pub fn set_spec<H: Host>(app: &H, spec: usize) -> Result<(), String> {
    let mut st = app.state().locked();
    switch_spec(app, &mut st, spec)
}

/// `set_spec` on a held state: the log's level-up switches here too.
fn switch_spec<H: Host>(app: &H, st: &mut App, spec: usize) -> Result<(), String> {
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
    loadouts_changed(app, st)?;
    emit_plan(app, panel_view_of(st));
    // the Guide's gems follow the spec's class
    for event in [Event::Gems, Event::Guide] {
        app.emit(event);
    }
    Ok(())
}

/// After the active Loadout changed: the last one's runtime state goes, the new one's
/// name shows, and every window catches up. The caller holds the state, so
/// anything that locks it again runs on its own thread.
fn switched<H: Host>(handle: &H, st: &mut App) {
    st.epoch += 1;
    st.pending = None;
    st.gems = Gems::default();
    st.refunding.clear();
    st.refund_unchecked = false;
    st.unconfirmed = None;
    let name = st.saved.loadouts.get(st.saved.active).map(store::loadout_name).unwrap_or_default();
    st.synced = Some(i18n::tr("msg.switched", &[("name", &name)]));
    store::save_later(&st.path, &st.saved);
    emit_plan(handle, panel_view_of(st));
    for event in [Event::Gems, Event::Items, Event::Guide] {
        handle.emit(event);
    }
    handle.emit(Event::Loadouts(st.saved.loadout_list()));
    let h = handle.clone();
    std::thread::spawn(move || {
        upgrade_build(h.clone());
        import_gems(&h, true);
    });
}

/// Something about the Loadouts changed but not which is active: save and tell the windows.
fn loadouts_changed<H: Host>(handle: &H, st: &mut App) -> Result<Vec<store::LoadoutEntry>, String> {
    store::save(&st.path, &st.saved)?;
    let list = st.saved.loadout_list();
    handle.emit(Event::Loadouts(list.clone()));
    Ok(list)
}

pub fn switch_loadout<H: Host>(handle: &H, index: usize) -> Result<(), String> {
    let mut st = handle.state().locked();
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
pub fn open_editor<H: Host>(app: &H, mode: &str, index: usize) -> Result<Setup, String> {
    if mode == "edit" {
        switch_loadout(app, index)?;
    }
    let mut st = app.state().locked();
    st.pending = None;
    st.editor_epoch = Some(st.epoch);
    let mut setup = current_setup_of(&st);
    match mode {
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
pub fn close_editor(app: &mut App) {
    app.pending = None;
    app.editor_epoch = None;
}

pub fn delete_loadout<H: Host>(app: &H, index: usize) -> Result<(), String> {
    let mut st = app.state().locked();
    let was = st.saved.active;
    st.saved.delete_loadout(index)?;
    if index == was {
        switched(app, &mut st);
    } else {
        loadouts_changed(app, &mut st)?;
    }
    Ok(())
}

/// Loads the saved state at launch (making a first Loadout when there's none, repairing old
/// binds) and works out What's new since the version last run. `version` is this app's.
pub fn launch(path: PathBuf, version: &str) -> App {
    let mut saved = store::load(&path);
    saved.ensure_loadout();
    // binds from before a modifier was required would take a bare key from the game
    if saved.binds.repair() {
        store::save_later(&path, &saved);
    }
    keys::set(saved.binds.clone());
    i18n::apply(saved.language.as_deref());
    let first_run = saved.build.is_none();
    // what's new since the last version run here; a fresh install starts with nothing to show
    let whats_new = if first_run && saved.seen_version.is_empty() {
        saved.seen_version = version.to_string();
        store::save_later(&path, &saved);
        Vec::new()
    } else if saved.seen_version != version {
        changelog::since(changelog::bundled(), &saved.seen_version, version)
    } else {
        Vec::new()
    };
    App::new(path, saved, whats_new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A shell with no windows, to run the log handler against.
    #[derive(Clone)]
    struct NoWindows(Arc<AppState>);

    impl Host for NoWindows {
        fn state(&self) -> &AppState {
            &self.0
        }
        fn emit(&self, _: Event) {}
        fn open_main(&self, _: Option<&'static str>) {}
    }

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
    fn fixture(name: &str, alt: bool) -> (NoWindows, PathBuf) {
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
        let app = NoWindows(Arc::new(Mutex::new(App::new(dir.join("state.json"), saved, Vec::new()))));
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

    fn level(who: &str, n: u32) -> String {
        format!("{HEAD}: {who} (Marauder) is now level {n}")
    }

    #[test]
    fn the_followed_characters_deaths_count_in_their_act() {
        let (h, dir) = fixture("deaths", false);
        on_log_line(&h, &level("Main", 3));
        on_log_line(&h, &first_zone());
        on_log_line(&h, &format!("{HEAD}: Main has been slain."));
        on_log_line(&h, &format!("{HEAD}: Main has been slain."));
        // a party member's death isn't Main's
        on_log_line(&h, &format!("{HEAD}: Friend has been slain."));
        let st = h.state().locked();
        assert_eq!(st.saved.guide["main"].deaths, vec![0, 2]);
        assert_eq!(guide_view_of(&st, true).deaths, vec![0, 2]);
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn entering_a_trials_area_counts_the_trial_until_unticked() {
        let (h, dir) = fixture("trials", false);
        on_log_line(&h, &level("Main", 9));
        on_log_line(&h, &format!("{HEAD}Generating level 9 area \"1_1_7_1\" with seed 1"));
        let done = |h: &NoWindows| guide_view_of(&h.state().locked(), true).trials.iter().filter(|t| t.done).map(|t| t.trial.area.clone()).collect::<Vec<_>>();
        assert_eq!(done(&h), ["1_1_7_1"]);
        let view = guide_view_of(&h.state().locked(), true);
        assert_eq!(view.trials.len(), 12);
        assert_eq!(view.trials.iter().filter(|t| t.trial.lab == 0).count(), 6);
        guide_trial(&h, "1_1_7_1", false).unwrap();
        assert!(done(&h).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_level_that_reaches_a_later_spec_offers_it_or_switches() {
        let (h, dir) = fixture("specs", false);
        let title = |h: &NoWindows| {
            let st = h.state().locked();
            st.saved.build.as_ref().unwrap().specs[st.saved.spec].title.clone()
        };
        assert!(title(&h).starts_with("Lvl 01-30"));
        on_log_line(&h, &level("Main", 30));
        assert_eq!(spec_offer(&h.state().locked()), None);
        on_log_line(&h, &level("Main", 31));
        let offer = spec_offer(&h.state().locked()).unwrap();
        assert!(offer.title.starts_with("Lvl 31-40") && offer.level == 31);
        assert_eq!(panel_view_of(&h.state().locked()).unwrap().spec_offer, Some(offer));
        // Not now: not offered again
        decline_spec_offer(&h).unwrap();
        assert_eq!(spec_offer(&h.state().locked()), None);
        // Switch by itself, from Settings: the next spec's level switches
        set_spec_auto(&h, true).unwrap();
        on_log_line(&h, &level("Main", 41));
        assert!(title(&h).starts_with("Lvl 41-60"), "{}", title(&h));
        assert_eq!(panel_view_of(&h.state().locked()).unwrap().spec_offer, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_gem_swap_shows_from_a_few_levels_before_the_next_spec() {
        let (h, dir) = fixture("swap", false);
        on_log_line(&h, &level("Main", 20));
        assert_eq!(gems_view_of(&h.state().locked()).unwrap().swap, None);
        on_log_line(&h, &level("Main", 28));
        let swap = gems_view_of(&h.state().locked()).unwrap().swap.expect("a swap at 31");
        assert_eq!(swap.level, 31);
        assert!(!swap.add.is_empty() || !swap.remove.is_empty());
        // a Skill set the player picked stays theirs
        set_skill_set(&h, Some(0)).unwrap();
        assert_eq!(gems_view_of(&h.state().locked()).unwrap().swap, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_loadout_code_brings_the_character_but_never_overwrites() {
        let (h, dir) = fixture("share", false);
        h.state().locked().saved.input = include_str!("../tests/pohx-rf.txt").trim().to_string();
        on_log_line(&h, &level("Main", 12));
        let code = loadout_code(&h, 0).unwrap();
        let points = h.state().locked().saved.allocated.clone();
        // a friend's app, with nobody called Main
        let (friend, dir2) = fixture("share-friend", false);
        {
            let mut st = friend.state().locked();
            st.saved.character = "Buddy".into();
            st.saved.stash();
        }
        let name = import_loadout_code(&friend, &code).unwrap();
        let st = friend.state().locked();
        assert_eq!(st.saved.loadouts.len(), 2);
        assert_eq!(store::loadout_name(&st.saved.loadouts[1]), name);
        assert_eq!(st.saved.tracked("Main").unwrap().allocated, points);
        assert_eq!(st.saved.guide["main"].level, Some(12));
        assert!(st.saved.loadouts[1].build.is_some());
        drop(st);
        // back into the app that has Main already: its points stay
        h.state().locked().saved.allocated.push(1);
        let mine = h.state().locked().saved.allocated.clone();
        import_loadout_code(&h, &code).unwrap();
        let mut st = h.state().locked();
        st.saved.stash();
        assert_eq!(st.saved.tracked("Main").unwrap().allocated, mine);
        drop(st);
        assert!(import_loadout_code(&h, "not a code").is_err());
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(dir2);
    }

    #[test]
    fn after_the_campaign_ticks_what_the_app_knows() {
        let (h, dir) = fixture("after", false);
        let view = |h: &NoWindows| guide_view_of(&h.state().locked(), true).after;
        assert_eq!(view(&h).iter().map(|a| a.id).collect::<Vec<_>>(), AFTER);
        assert!(view(&h).iter().all(|a| !a.done));
        guide_after(&h, "maps", true).unwrap();
        assert!(view(&h).iter().any(|a| a.id == "maps" && a.done && !a.auto));
        // following the last spec by level
        let last = h.state().locked().saved.build.as_ref().unwrap().specs.len() - 1;
        set_spec(&h, last).unwrap();
        assert!(view(&h).iter().any(|a| a.id == "spec" && a.done && a.auto));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_characters_lines_are_undone_when_it_levels_up() {
        let (h, dir) = fixture("undo", false);
        // the player confirmed Main earlier, then the game restarted
        h.state().locked().playing = Some("Main".into());
        let before = h.state().locked().saved.allocated.clone();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone()] {
            on_log_line(&h, line);
        }
        {
            let st = h.state().locked();
            assert!(st.saved.allocated.contains(&point), "applied straight away");
            assert!(step_of(&st, "main") > 0);
        }
        on_log_line(&h, &level_up("Alt"));
        let st = h.state().locked();
        assert_eq!(st.saved.allocated, before, "Alt's point taken back off Main");
        assert_eq!(step_of(&st, "main"), 0, "and Main's guide put back");
        assert!(st.saved.guide.get("main").is_none_or(|g| g.timer.is_none()), "and its run timer");
        assert_eq!(st.paused_for(), Some("Alt"));
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_followed_characters_level_up_keeps_them() {
        let (h, dir) = fixture("keep", false);
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone(), &level_up("Main")] {
            on_log_line(&h, line);
        }
        let st = h.state().locked();
        assert!(st.saved.allocated.contains(&point));
        assert!(step_of(&st, "main") > 0);
        assert!(st.unconfirmed.is_none());
        // confirmed: what comes next applies without being kept to undo
        drop(st);
        on_log_line(&h, &first_zone());
        assert!(h.state().locked().unconfirmed.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_lines_move_to_the_other_characters_loadout() {
        let (h, dir) = fixture("move", true);
        let before = h.state().locked().saved.allocated.clone();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone(), &level_up("Alt")] {
            on_log_line(&h, line);
        }
        let st = h.state().locked();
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
    fn a_loadout_with_no_character_follows_whoever_plays() {
        let (h, dir) = fixture("unlinked", false);
        h.state().locked().saved.character = String::new();
        let (point, take) = next_point();
        for line in [OPENED, &take, &first_zone(), &level_up("Anyone")] {
            on_log_line(&h, line);
        }
        let st = h.state().locked();
        assert!(st.saved.allocated.contains(&point), "the point stays");
        assert!(step_of(&st, "") > 0, "and the guide moved on");
        assert_eq!(st.saved.guide_progress().level, Some(5), "with the level");
        assert_eq!(st.paused_for(), None);
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_loadout_with_no_character_still_moves_to_a_characters_own() {
        let (h, dir) = fixture("unlinked-move", true);
        h.state().locked().saved.character = String::new();
        let (point, take) = next_point();
        for line in [OPENED, &take, &level_up("Alt")] {
            on_log_line(&h, line);
        }
        let st = h.state().locked();
        assert_eq!(st.saved.character, "Alt", "Alt has a Loadout of its own");
        assert!(st.saved.allocated.contains(&point));
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn marking_an_act_done_moves_the_guide_to_the_next_act() {
        let (h, dir) = fixture("act-done", false);
        let steps = guide::steps(guide::route(), &guide::Options::default());
        let act2 = steps.iter().position(|s| s.act == 2).unwrap();
        guide_complete_act(&h, 1).unwrap();
        assert_eq!(step_of(&h.state().locked(), "main"), act2);
        // an act already behind the current step leaves it be
        guide_jump(&h, act2 + 3).unwrap();
        guide_complete_act(&h, 1).unwrap();
        assert_eq!(step_of(&h.state().locked(), "main"), act2 + 3);
        // the last act: the campaign is done
        let last = steps.last().unwrap().act;
        guide_complete_act(&h, last).unwrap();
        assert_eq!(step_of(&h.state().locked(), "main"), steps.len());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_of_loadout_by_hand_keeps_what_the_log_did() {
        let (h, dir) = fixture("by-hand", false);
        let (point, take) = next_point();
        on_log_line(&h, &take);
        // the player picked another spec: the snapshot was for the old one
        h.state().locked().epoch += 1;
        on_log_line(&h, &level_up("Alt"));
        assert!(h.state().locked().saved.allocated.contains(&point));
        let _ = std::fs::remove_dir_all(dir);
    }

    // ---- found by Bombadil (tests/fuzz) ----

    /// What Save sends to hand the followed Loadout to `who`, with `taken` points.
    fn save_for(who: &str, taken: usize) -> SaveSetup {
        SaveSetup { name: "Loadout".into(), create: false, keep: false, spec: SPEC, account: String::new(), character: who.into(), taken: Some(taken), asc_taken: Some(0) }
    }

    #[test]
    fn a_loadout_given_to_another_character_leaves_the_first_its_points() {
        let (h, dir) = fixture("relink", false);
        on_log_line(&h, &level_up("Main"));
        let (point, take) = next_point();
        on_log_line(&h, &take);
        save_setup(&h, save_for("Alt", 10)).unwrap();
        let st = h.state().locked();
        assert_eq!(st.saved.character, "Alt");
        assert!(st.saved.tracked("Main").unwrap().allocated.contains(&point), "the point Main took since the last switch");
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn undoing_another_characters_play_keeps_what_the_player_did_by_hand() {
        let (h, dir) = fixture("undo-by-hand", false);
        let (point, take) = next_point();
        for line in [OPENED, &take] {
            on_log_line(&h, line);
        }
        guide_options(&h, guide::Options { bandit: guide::Bandit::Alira }).unwrap();
        guide_after(&h, "maps", true).unwrap();
        guide_trial(&h, "1_1_7_1", true).unwrap();
        guide_jump(&h, 7).unwrap();
        on_log_line(&h, &level_up("Alt"));
        let st = h.state().locked();
        assert!(!st.saved.allocated.contains(&point), "Alt's point taken back off Main");
        let g = &st.saved.guide["main"];
        assert_eq!((g.options.bandit, g.step), (guide::Bandit::Alira, 7));
        assert_eq!((g.after_done.as_slice(), g.trials.as_slice()), (["maps".to_string()].as_slice(), ["1_1_7_1".to_string()].as_slice()));
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_characters_run_is_never_the_personal_best() {
        let (h, dir) = fixture("undo-best", false);
        on_log_line(&h, OPENED);
        for (i, area) in ["1_1_1", "2_11_endgame_town"].iter().enumerate() {
            on_log_line(&h, &format!("2026/11/10 12:0{i}:00 3336199872 e63da844 [INFO Client 54611] Generating level 2 area \"{area}\" with seed 1"));
        }
        assert!(!h.state().locked().saved.best_run.is_empty(), "a whole run");
        on_log_line(&h, &level_up("Alt"));
        let st = h.state().locked();
        assert!(st.saved.best_acts.is_empty() && st.saved.best_run.is_empty(), "undone with its act times");
        drop(st);
        let _ = std::fs::remove_dir_all(dir);
    }
}
