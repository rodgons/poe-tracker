// The Main window: the one app window away from the game, in sections (Tree, Gems, Items, Guide,
// Build, Settings). Hierarchy: Cinzel gold for what a page is, ink for what to read, muted tones
// for what's done or secondary, and the state hues only where something needs doing.
use crate::icons::{icon, Icon};
use crate::minitree::Camera;
use crate::shell::Shell;
use crate::text::{from_markdown, rich, t, tf};
use crate::theme::*;
use crate::tip::{Tip, TipLayer};
use crate::widgets::{button, small_button, Select, TextInput};
use crate::{prefs, updater};
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, ListAlignment, ListState, MouseMoveEvent,
    ScrollHandle, Task, WeakEntity, Window,
};
use poe_tracker_core::app::{self as core, BuildView, Event, GemsView, GuideView, ItemsView, Setup, SpecChoice};
use poe_tracker_core::{changelog, keys::Binds, locks::Locked, poeapi, store::LoadoutEntry};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Tree,
    Gems,
    Items,
    Guide,
    Build,
    Settings,
}

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Section::Tree => "tree",
            Section::Gems => "gems",
            Section::Items => "items",
            Section::Guide => "guide",
            Section::Build => "build",
            Section::Settings => "settings",
        }
    }
    pub fn from(name: &str) -> Option<Section> {
        Some(match name {
            "tree" => Section::Tree,
            "gems" => Section::Gems,
            "items" => Section::Items,
            "guide" => Section::Guide,
            "build" => Section::Build,
            "settings" => Section::Settings,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    Keep,
    Import,
    Hand,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    New,
    Copy,
    Edit,
}

/// The Build section's editor (New, Duplicate and Edit open it).
pub struct Editor {
    pub mode: Option<(Mode, usize)>,
    /// anything changed and not saved yet
    pub draft: bool,
    pub name: Entity<TextInput>,
    pub input: Entity<TextInput>,
    pub account: Entity<TextInput>,
    pub character: Entity<TextInput>,
    pub taken: Entity<TextInput>,
    pub asc_taken: Entity<TextInput>,
    pub spec: Entity<Select>,
    pub char_pick: Entity<Select>,
    pub specs: Vec<SpecChoice>,
    pub order: Vec<String>,
    pub picked: bool,
    pub loaded: String,
    pub load_err: String,
    pub save_err: String,
    pub list_err: String,
    pub loading: bool,
    pub saving: Option<bool>,
    pub seed: Seed,
    pub chars: Vec<poeapi::Character>,
    /// the names in the character picker, in its order
    pub char_names: Vec<String>,
    pub found: (String, bool),
    pub finding: bool,
    pub current_only: bool,
    pub known: Vec<String>,
    /// "Don't link a character": no account, no Character, points by hand
    pub unlinked: bool,
    /// Import code: the box to paste a Loadout code into is open, and what came of the last try
    pub code_open: bool,
    pub code: Entity<TextInput>,
    pub code_busy: bool,
    pub code_msg: (String, bool),
    /// the Loadout whose code was copied last, and a word on its length when it's long
    pub code_row: Option<usize>,
    pub code_note: String,
}

pub struct Upd {
    /// "ready" (downloaded, restart left) or "available"
    pub kind: Option<&'static str>,
    pub next: String,
    pub busy: bool,
    pub err: String,
}

/// What OK does in a confirm dialog.
pub type OnConfirm = Box<dyn Fn(&mut Main, &mut Window, &mut Context<Main>)>;

pub struct Confirm {
    pub message: String,
    pub ok: OnConfirm,
}

pub struct Main {
    pub shell: Shell,
    pub section: Option<Section>,
    pub build: Option<BuildView>,
    pub gems: Option<GemsView>,
    pub items: Option<ItemsView>,
    pub guide: Option<GuideView>,
    pub setup: Setup,
    pub has_build: bool,
    pub loadouts: Vec<LoadoutEntry>,
    pub binds: Binds,
    pub permission: String,
    pub version: String,
    pub upd: Upd,
    pub whats_new: Vec<changelog::Entry>,
    pub sync: (bool, String, bool),
    pub cam: Rc<RefCell<Camera>>,
    pub hits: Rc<RefCell<crate::minitree::Hits>>,
    pub tip: Entity<TipLayer>,
    pub tip_seq: u64,
    pub copied: Option<(String, Instant)>,
    pub open_rows: HashSet<usize>,
    pub hl_row: Option<(usize, Instant)>,
    pub scroll: HashMap<&'static str, ScrollHandle>,
    pub guide_list: ListState,
    pub guide_rows: Rc<Vec<crate::guide_sec::GRow>>,
    pub guide_jump: bool,
    pub skill_select: Entity<Select>,
    pub item_select: Entity<Select>,
    pub bandit_select: Entity<Select>,
    pub language_select: Entity<Select>,
    pub ed: Editor,
    pub points: Entity<TextInput>,
    pub points_task: Option<Task<()>>,
    pub flash: HashMap<&'static str, (String, Instant)>,
    pub recording: Option<&'static str>,
    pub bind_err: String,
    pub log_err: String,
    pub confirm: Option<Confirm>,
    pub focus: FocusHandle,
    pub tasks: Vec<Task<()>>,
    pub weak: WeakEntity<Main>,
    /// a gem card's width in the Gems section's grid
    pub gem_card: f32,
}

fn text_input(cx: &mut Context<Main>, placeholder: &str) -> Entity<TextInput> {
    let p = placeholder.to_string();
    cx.new(|cx| TextInput::new(cx, p))
}

impl Main {
    pub fn new(shell: Shell, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak = cx.entity().downgrade();
        let select = |cx: &mut Context<Main>, id: &str| cx.new(|_| Select::new(id));
        let ed = Editor {
            mode: None,
            draft: false,
            name: text_input(cx, ""),
            input: cx.new(|cx| TextInput::new(cx, "https://pobb.in/… or eNrtvW…").mono()),
            account: text_input(cx, "Name#1234"),
            character: text_input(cx, ""),
            taken: cx.new(|cx| TextInput::new(cx, "0").numeric()),
            asc_taken: cx.new(|cx| TextInput::new(cx, "0").numeric()),
            spec: select(cx, "spec"),
            char_pick: select(cx, "charPick"),
            specs: Vec::new(),
            order: Vec::new(),
            picked: false,
            loaded: String::new(),
            load_err: String::new(),
            save_err: String::new(),
            list_err: String::new(),
            loading: false,
            saving: None,
            seed: Seed::Hand,
            chars: Vec::new(),
            char_names: Vec::new(),
            found: (String::new(), false),
            finding: false,
            current_only: prefs::get().current_only,
            unlinked: false,
            known: Vec::new(),
            code_open: false,
            code: cx.new(|cx| TextInput::new(cx, "POET1-…").mono()),
            code_busy: false,
            code_msg: (String::new(), false),
            code_row: None,
            code_note: String::new(),
        };
        let (version, update_ready, update_offer, whats_new) = {
            let st = shell.state.locked();
            (env!("CARGO_PKG_VERSION").to_string(), st.update_ready.clone(), st.update_offer.clone(), core::whats_new(&st))
        };
        let setup = core::current_setup_of(&shell.state.locked());
        let mut m = Main {
            setup,
            shell,
            section: None,
            build: None,
            gems: None,
            items: None,
            guide: None,
            has_build: false,
            loadouts: Vec::new(),
            binds: poe_tracker_core::keys::current(),
            permission: crate::platform::permission().to_string(),
            version,
            upd: Upd { kind: None, next: String::new(), busy: false, err: String::new() },
            whats_new,
            sync: (false, String::new(), false),
            cam: Rc::new(RefCell::new(Camera::new(1.))),
            hits: Default::default(),
            tip: cx.new(|_| TipLayer::new()),
            tip_seq: 0,
            copied: None,
            open_rows: HashSet::new(),
            hl_row: None,
            scroll: HashMap::new(),
            guide_list: ListState::new(0, ListAlignment::Top, px(600.)),
            guide_rows: Rc::new(Vec::new()),
            guide_jump: false,
            skill_select: select(cx, "skillSet"),
            item_select: select(cx, "itemSet"),
            bandit_select: select(cx, "bandit"),
            language_select: cx.new(|_| {
                let mut s = Select::new("language");
                s.small = false;
                s
            }),
            ed,
            points: cx.new(|cx| TextInput::new(cx, "5").numeric()),
            points_task: None,
            flash: HashMap::new(),
            recording: None,
            bind_err: String::new(),
            log_err: String::new(),
            confirm: None,
            focus: cx.focus_handle(),
            tasks: Vec::new(),
            weak: weak.clone(),
            gem_card: 420.,
        };
        m.wire(window, cx);
        if let Some(v) = update_ready {
            m.upd = Upd { kind: Some("ready"), next: v, busy: false, err: String::new() };
        } else if let Some(v) = update_offer {
            m.upd = Upd { kind: Some("available"), next: v, busy: false, err: String::new() };
        }
        m.load_tree();
        m.load_setup(cx);
        m.loadouts = m.shell.state.locked().saved.loadout_list();
        m.load_gems(cx);
        m.load_items(cx);
        m.load_guide(cx);
        m.show_languages(cx);
        let section = if m.has_build { Section::from(&prefs::get().section).unwrap_or(Section::Tree) } else { Section::Build };
        m.show(section, window, cx);
        if !m.has_build && m.loadouts.len() <= 1 {
            let i = m.active_loadout().unwrap_or(0);
            m.open_editor(Mode::Edit, i, window, cx);
        }
        // "as of", the run clock and the short "Copied"/"Saved" notes count on
        let tick = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let Ok(()) = this.update(cx, |m, cx| m.tick(cx)) else { return };
        });
        m.tasks.push(tick);
        m
    }

    /// Hooks the controls' callbacks to this window.
    fn wire(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let w = self.weak.clone();
        self.skill_select.update(cx, |s, _| {
            let w = w.clone();
            s.on_change(move |i, _, cx| {
                let _ = w.update(cx, |m, _| drop(core::set_skill_set(&m.shell, Some(i))));
            })
        });
        self.item_select.update(cx, |s, _| {
            let w = w.clone();
            s.on_change(move |i, _, cx| {
                let _ = w.update(cx, |m, _| drop(core::set_item_set(&m.shell, Some(i))));
            })
        });
        self.bandit_select.update(cx, |s, _| {
            let w = w.clone();
            s.on_change(move |i, _, cx| {
                let _ = w.update(cx, |m, _| {
                    use poe_tracker_core::guide::Bandit;
                    let bandit = [Bandit::Kill, Bandit::Oak, Bandit::Kraityn, Bandit::Alira][i.min(3)];
                    let _ = core::guide_options(&m.shell, poe_tracker_core::guide::Options { bandit });
                });
            })
        });
        self.language_select.update(cx, |s, _| {
            let w = w.clone();
            s.on_change(move |i, _, cx| {
                let _ = w.update(cx, |m, cx| m.set_language(i, cx));
            })
        });
        crate::build_sec::wire(self, cx);
        crate::settings_sec::wire(self, cx);
    }

    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let before = self.flash.len();
        self.flash.retain(|_, (_, at)| now.duration_since(*at) < Duration::from_millis(1500));
        let mut changed = before != self.flash.len();
        if self.copied.as_ref().is_some_and(|(_, at)| now.duration_since(*at) > Duration::from_millis(1400)) {
            self.copied = None;
            changed = true;
        }
        if self.hl_row.as_ref().is_some_and(|(_, at)| now.duration_since(*at) > Duration::from_millis(1600)) {
            self.hl_row = None;
            changed = true;
        }
        // the run clock while it counts; "as of" every 30 s
        let clock = self.section == Some(Section::Guide) && self.guide.as_ref().and_then(|g| g.timer.as_ref()).is_some_and(|t| t.since.is_some());
        if clock {
            self.guide_list.remeasure_items(0..1);
        }
        let asof = self.section == Some(Section::Gems) && core::now_secs() % 30 == 0;
        if changed || clock || asof {
            cx.notify();
        }
    }

    // ---- what changed in core ----

    pub fn on_event(&mut self, e: Event, window: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Gems => {
                self.load_gems(cx);
                // a new Build or Tree spec changes the Item set
                self.load_items(cx);
            }
            Event::Items => self.load_items(cx),
            Event::Guide => {
                self.load_guide(cx);
                // the Character's level comes with the gems import and the log: the banner shows it
                self.load_tree();
            }
            Event::Plan(_) => {
                self.load_tree();
                self.load_setup(cx);
            }
            Event::Loadouts(list) => self.loadouts = list,
            Event::Binds(b) => self.binds = b,
            Event::Language(_) => {
                self.show_languages(cx);
                self.load_setup(cx);
                self.load_gems(cx);
                self.load_items(cx);
                self.load_guide(cx);
                crate::build_sec::refresh_specs(self, cx);
                window.set_window_title(&self.title());
            }
            Event::Resynced(msg) => self.sync = (false, msg, false),
            Event::ResyncError(err) => {
                self.sync = (false, t(if err.needs_account { "nav.needsAccount" } else { "nav.resyncFailed" }), true);
                self.show(Section::Build, window, cx);
                if self.ed.mode.map(|(m, _)| m) != Some(Mode::Edit) {
                    let i = self.active_loadout().unwrap_or(0);
                    self.open_editor(Mode::Edit, i, window, cx);
                }
                self.ed.seed = Seed::Import;
                self.ed.save_err = err.message;
            }
        }
        cx.notify();
    }

    pub fn on_update(&mut self, s: updater::Status, cx: &mut Context<Self>) {
        match s {
            updater::Status::Ready(v) => self.upd = Upd { kind: Some("ready"), next: v, busy: false, err: String::new() },
            updater::Status::Available(v) => {
                if self.upd.kind != Some("ready") {
                    self.upd = Upd { kind: Some("available"), next: v, busy: false, err: String::new() };
                }
            }
            updater::Status::Progress(v) => {
                self.upd.busy = true;
                self.upd.next = v;
            }
            updater::Status::Error(e) => {
                self.upd.busy = false;
                self.upd.err = e;
            }
        }
        cx.notify();
    }

    pub fn load_tree(&mut self) {
        self.build = core::build_view_of(&self.shell.state.locked());
    }

    pub fn load_gems(&mut self, cx: &mut Context<Self>) {
        self.gems = core::gems_view_of(&self.shell.state.locked());
        if let Some(v) = &self.gems {
            let (opts, sel) = (v.skill_sets.clone(), v.skill_set.unwrap_or(0));
            self.skill_select.update(cx, |s, cx| s.set(opts, sel, cx));
        }
    }

    pub fn load_items(&mut self, cx: &mut Context<Self>) {
        self.items = core::items_view_of(&self.shell.state.locked());
        if let Some(v) = &self.items {
            let (opts, sel) = (v.item_sets.clone(), v.item_set.unwrap_or(0));
            self.item_select.update(cx, |s, cx| s.set(opts, sel, cx));
        }
    }

    pub fn load_guide(&mut self, cx: &mut Context<Self>) {
        let v = core::guide_view_of(&self.shell.state.locked(), false);
        use poe_tracker_core::guide::Bandit;
        let b = match v.options.bandit {
            Bandit::Kill => 0,
            Bandit::Oak => 1,
            Bandit::Kraityn => 2,
            Bandit::Alira => 3,
        };
        let names = ["kill", "oak", "kraityn", "alira"].iter().map(|b| t(&format!("guide.bandit.{b}"))).collect();
        self.bandit_select.update(cx, |s, cx| s.set(names, b, cx));
        self.guide = Some(v);
        crate::guide_sec::rows(self);
    }

    /// The saved build as it stands, into the Build section (unless there's a draft) and Settings.
    pub fn load_setup(&mut self, cx: &mut Context<Self>) {
        let s = core::current_setup_of(&self.shell.state.locked());
        self.has_build = !s.specs.is_empty();
        if self.section.is_some_and(|sec| self.locked(sec)) {
            self.leave(Section::Build, cx);
            self.section = Some(Section::Build);
        }
        crate::settings_sec::show_setup(self, &s, cx);
        // a tick or re-sync while editing the followed loadout shows in the editor
        if self.ed.mode.map(|(m, _)| m) == Some(Mode::Edit) && !self.ed.draft {
            self.ed.known = s.known.clone();
            let (ch, tk, at) = (s.character.clone(), s.taken.to_string(), s.asc_taken.to_string());
            self.ed.character.update(cx, |i, cx| i.set(ch, cx));
            self.ed.taken.update(cx, |i, cx| i.set(tk, cx));
            self.ed.asc_taken.update(cx, |i, cx| i.set(at, cx));
        }
        self.setup = s;
    }

    pub fn active_loadout(&self) -> Option<usize> {
        self.loadouts.iter().position(|l| l.active)
    }

    // ---- sections ----

    /// Until a build is saved only Build and Settings open (Settings holds the Language and Client.txt).
    pub fn locked(&self, s: Section) -> bool {
        !self.has_build && s != Section::Build && s != Section::Settings
    }

    pub fn title(&self) -> String {
        match self.section {
            Some(s) => format!("POE Tracker · {}", t(&format!("section.{}", s.name()))),
            None => "POE Tracker".into(),
        }
    }

    /// Going from the Tree section to `next` lets go of the tree's art, and the graphics card's
    /// copies of it: it's cut again from the disk cache when the section next shows.
    fn leave(&self, next: Section, cx: &mut Context<Self>) {
        if self.section == Some(Section::Tree) && next != Section::Tree {
            for img in crate::images::forget_tree() {
                cx.drop_image(img, None);
            }
            crate::images::give_back();
        }
    }

    pub fn show(&mut self, mut s: Section, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked(s) {
            s = Section::Build;
        }
        self.leave(s, cx);
        self.section = Some(s);
        self.hide_tip(cx);
        window.set_window_title(&self.title());
        prefs::update(|p| p.section = s.name().into());
        match s {
            Section::Gems => {
                self.load_gems(cx);
                core::import_gems(&self.shell, false);
            }
            Section::Items => {
                self.load_items(cx);
                core::refresh_items(&self.shell);
            }
            Section::Guide => {
                self.load_guide(cx);
                self.guide_jump = true;
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn scroll(&mut self, key: &'static str) -> ScrollHandle {
        self.scroll.entry(key).or_default().clone()
    }

    // ---- the tooltip ----

    pub fn show_tip(&mut self, id: u64, tip: Tip, cx: &mut Context<Self>) {
        self.tip.update(cx, |l, cx| {
            if l.tip.as_ref().map(|(i, t)| (*i, t)) != Some((id, &tip)) {
                l.tip = Some((id, tip));
            }
            cx.notify();
        });
    }

    pub fn hide_tip_of(&mut self, id: u64, cx: &mut Context<Self>) {
        self.tip.update(cx, |l, cx| {
            if l.tip.as_ref().is_some_and(|(i, _)| *i == id) {
                l.tip = None;
                cx.notify();
            }
        });
    }

    pub fn hide_tip(&mut self, cx: &mut Context<Self>) {
        self.tip.update(cx, |l, cx| {
            if l.tip.take().is_some() {
                cx.notify();
            }
        });
    }

    /// A hover hint on `el`: a plain line, shown at once and following the mouse.
    pub fn hint<E: InteractiveElement + StatefulInteractiveElement>(&mut self, el: E, text: String, _cx: &mut Context<Self>) -> E {
        self.tip_seq += 1;
        let id = self.tip_seq;
        let w = self.weak.clone();
        el.on_hover(move |on, _, cx| {
            let text = text.clone();
            let _ = w.update(cx, |m, cx| if *on { m.show_tip(id, Tip::Hint(text), cx) } else { m.hide_tip_of(id, cx) });
        })
    }

    /// A game-style tooltip on `el`.
    pub fn tooltip<E: InteractiveElement + StatefulInteractiveElement>(&mut self, el: E, tip: Tip) -> E {
        self.tip_seq += 1;
        let id = self.tip_seq;
        let w = self.weak.clone();
        el.on_hover(move |on, _, cx| {
            let tip = tip.clone();
            let _ = w.update(cx, |m, cx| if *on { m.show_tip(id, tip, cx) } else { m.hide_tip_of(id, cx) });
        })
    }

    // ---- actions ----

    pub fn copy(&mut self, text: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        self.copied = Some((text.to_string(), Instant::now()));
        cx.notify();
    }

    pub fn ask(&mut self, message: String, ok: impl Fn(&mut Main, &mut Window, &mut Context<Main>) + 'static, cx: &mut Context<Self>) {
        self.confirm = Some(Confirm { message, ok: Box::new(ok) });
        cx.notify();
    }

    pub fn flash(&mut self, key: &'static str, text: String, cx: &mut Context<Self>) {
        self.flash.insert(key, (text, Instant::now()));
        cx.notify();
    }

    fn resync(&mut self, cx: &mut Context<Self>) {
        self.ed.save_err.clear();
        self.sync = (true, String::new(), false);
        core::resync(&self.shell);
        cx.notify();
    }

    fn set_language(&mut self, i: usize, cx: &mut Context<Self>) {
        let languages = poe_tracker_core::i18n::strings(None).languages;
        let tag = if i == 0 { None } else { languages.get(i - 1).map(|l| l.tag.clone()) };
        match core::set_language(&self.shell, tag) {
            Ok(_) => self.flash("language", t("settings.saved"), cx),
            Err(e) => self.flash("language", e, cx),
        }
    }

    pub fn show_languages(&mut self, cx: &mut Context<Self>) {
        let setting = self.shell.state.locked().saved.language.clone();
        let s = poe_tracker_core::i18n::strings(setting.clone());
        let system = s.languages.iter().find(|l| l.tag == s.system).map_or("English".to_string(), |l| l.name.clone());
        let mut options = vec![tf("settings.followSystem", &[("name", &system)])];
        options.extend(s.languages.iter().map(|l| l.name.clone()));
        let sel = setting.and_then(|tag| s.languages.iter().position(|l| l.tag == tag)).map_or(0, |i| i + 1);
        self.language_select.update(cx, |sel_, cx| sel_.set(options, sel, cx));
    }

    fn update_now(&mut self, cx: &mut Context<Self>) {
        if self.upd.kind == Some("ready") {
            updater::restart(cx);
            return;
        }
        self.upd.busy = true;
        self.upd.err.clear();
        updater::install(self.shell.clone());
        cx.notify();
    }

    fn whats_new_seen(&mut self, cx: &mut Context<Self>) {
        self.whats_new.clear();
        let _ = core::whats_new_seen(&self.shell, env!("CARGO_PKG_VERSION"));
        cx.notify();
    }

    fn key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() && self.section == Some(Section::Settings) {
            crate::settings_sec::record(self, &e.keystroke, window, cx);
            cx.stop_propagation();
        }
    }

    // ---- drawing ----

    fn banner(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.active_loadout().and_then(|i| self.loadouts.get(i)).cloned();
        let view = self.build.as_ref().map(|b| b.view.clone());
        let v = view.as_ref();
        let asc = v.and_then(|v| v.asc.as_ref()).map(|a| asc_name(&a.name).to_string());
        let cls = self.build.as_ref().and_then(|b| core::CLASSES.get(b.class_id as usize)).map(|s| s.to_string());
        let mut who: Vec<AnyElement> = Vec::new();
        let character = self.build.as_ref().map(|b| b.character.clone()).filter(|c| !c.is_empty()).or(cur.as_ref().map(|c| c.character.clone()).filter(|c| !c.is_empty()));
        if let Some(ch) = character {
            who.push(div().text_color(c(INK)).font_weight(FontWeight::SEMIBOLD).child(ch).into_any_element());
        }
        if let Some(b) = &self.build {
            let lvl = b.level.map(|l| tf("header.level", &[("level", &format!("<b>{l}</b>"))]));
            let what = asc.clone().or(cls.clone()).unwrap_or_default();
            let line: Vec<String> = [lvl.unwrap_or_default(), what].into_iter().filter(|s| !s.is_empty()).collect();
            if !line.is_empty() {
                who.push(div().child(rich(&line.join(" "), Some(c(INK)))).into_any_element());
            }
        }
        if !self.has_build {
            who.push(div().child(t("nav.chooseBuildFirst")).into_any_element());
        }
        let mut who_line = div().flex().flex_wrap().items_center().gap_x(px(10.)).gap_y(px(4.)).mt(px(3.)).text_color(c(DIM)).text_size(px(14.));
        for (i, w) in who.into_iter().enumerate() {
            if i > 0 {
                who_line = who_line.child(div().text_color(c(FAINT)).child("·"));
            }
            who_line = who_line.child(w);
        }
        // a Loadout linked to no Character has nobody to re-sync from
        let linked = self.build.as_ref().is_some_and(|b| !b.character.is_empty());
        if self.has_build && linked {
            let (busy, text, bad) = self.sync.clone();
            let b = small_button("resync", if busy { t("nav.resyncing") } else { t("nav.resync") }, busy).px(px(10.)).py(px(2.)).text_size(px(12.5));
            let b = self.hint(b, t("nav.resyncHint"), cx).on_click(cx.listener(|m, _, _, cx| m.resync(cx)));
            who_line = who_line.child(div().flex().items_center().gap(px(8.)).child(b).child(div().text_size(px(12.5)).text_color(if bad { c(REFUND) } else { c(DIM) }).child(text)));
        }
        let name = cur.map(|c| c.name).filter(|n| !n.is_empty()).unwrap_or_else(|| "POE Tracker".into());
        let title = div()
            .id("curLoadout")
            .max_w_full()
            .truncate()
            .font_family(DISPLAY)
            .font_weight(FontWeight::BOLD)
            .text_size(px(24.))
            .line_height(px(29.))
            .text_color(c(ALLOC))
            .cursor_pointer()
            .hover(|s| s.underline())
            .child(name)
            .on_click(cx.listener(|m, _, window, cx| {
                if m.ed.mode.is_none() {
                    m.show_list(cx);
                }
                m.show(Section::Build, window, cx);
            }));
        let title = self.hint(title, t("nav.followingHint"), cx);
        let side = v.filter(|v| v.total > 0).map(|v| {
            let mut d = div().w(px(220.)).flex().flex_col().gap(px(5.)).text_size(px(13.)).text_color(c(DIM));
            d = d.child(row_between(t("header.passivePoints"), format!("{} / {}", v.done, v.total)));
            d = d.child(bar(v.done as f32 / v.total.max(1) as f32));
            if let Some(a) = &v.asc {
                d = d.child(row_between(t("header.ascPoints"), format!("{} / {}", a.done, a.total)));
            }
            d
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(18.))
            .px(px(24.))
            .pt(px(14.))
            .pb(px(12.))
            .bg(gradient(0x1d1912, 0x120f0b))
            .border_b_1()
            .border_color(c(PANEL_EDGE))
            .child(crate::sections::portrait(asc.as_deref(), cls.as_deref(), 58.))
            .child(div().flex_1().min_w_0().child(title).child(who_line))
            .children(side)
    }

    fn tabs(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = |m: &mut Main, s: Section, util: bool, ic: Option<Icon>, dot: bool, cx: &mut Context<Main>| {
            let current = m.section == Some(s);
            let locked = m.locked(s);
            let mut b = div()
                .id(s.name())
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(14.))
                .pt(px(11.))
                .pb(px(if util { 10. } else { 9. }))
                .border_b_2()
                .border_color(if current { c(ALLOC) } else { gpui::transparent_black() })
                .text_color(if current { c(ALLOC) } else { c(DIM) })
                .when(!util, |d| d.font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)))
                .when(util, |d| d.font_family(BODY).font_weight(FontWeight::SEMIBOLD).text_size(px(13.5)))
                .when(locked, |d| d.opacity(0.4))
                .when(!locked && !current, |d| d.hover(|s| s.text_color(c(INK))).cursor_pointer());
            if let Some(i) = ic {
                b = b.child(icon(i, 14., if current { c(ALLOC) } else { c(DIM) }));
            }
            b = b.child(t(&format!("section.{}", s.name())));
            if dot {
                b = b.child(div().size(px(8.)).rounded_full().bg(c(NEXT)));
            }
            let b = b.on_click(cx.listener(move |m, _, window, cx| m.show(s, window, cx)));
            if locked {
                m.hint(b, t("nav.chooseBuildFirst"), cx)
            } else if dot {
                m.hint(b, t("nav.notSaved"), cx)
            } else {
                b
            }
        };
        let mut nav = div().flex().flex_none().items_end().gap(px(2.)).px(px(16.)).bg(c(0x100e0a)).border_b_1().border_color(c(EDGE));
        for s in [Section::Tree, Section::Gems, Section::Items, Section::Guide] {
            nav = nav.child(tab(self, s, false, None, false, cx));
        }
        nav = nav.child(div().flex_1());
        if let Some(kind) = self.upd.kind {
            let (head, text, label) = if kind == "ready" {
                (t("update.ready"), format!("v{} → v{}", self.version, self.upd.next), t("update.restart"))
            } else {
                let label = if self.upd.busy {
                    tf("update.downloading", &[("version", &self.upd.next)])
                } else if !self.upd.err.is_empty() {
                    t("update.tryAgain")
                } else {
                    t("update.now")
                };
                (t("nav.newVersion"), tf("update.isOut", &[("next", &self.upd.next), ("version", &self.version)]), label)
            };
            let busy = self.upd.busy;
            nav = nav.child(
                div()
                    .self_center()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(4.))
                    .mr(px(8.))
                    .pl(px(10.))
                    .pr(px(5.))
                    .py(px(4.))
                    .rounded(px(8.))
                    .bg(ca(0x6fe04f14))
                    .border_1()
                    .border_color(ca(0x6fe04f73))
                    .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(c(0x6fe04f)).child(head.to_uppercase()))
                    .child(div().text_size(px(13.)).text_color(c(INK)).child(text))
                    .child(button("update", label, false, busy).px(px(10.)).py(px(4.)).text_size(px(12.5)).on_click(cx.listener(|m, _, _, cx| m.update_now(cx))))
                    .when(!self.upd.err.is_empty(), |d| d.child(div().w_full().text_size(px(12.)).text_color(c(REFUND)).child(self.upd.err.clone()))),
            );
        }
        nav = nav.child(tab(self, Section::Build, true, Some(Icon::Wrench), self.ed.draft, cx));
        nav = nav.child(tab(self, Section::Settings, true, Some(Icon::Gear), false, cx));
        nav.child(div().self_center().pl(px(10.)).pr(px(4.)).text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(c(PLAN)).child(format!("v{}", self.version)))
    }

    /// Problems that touch the whole app, each with a way to fix it.
    fn banners(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let mut out: Vec<AnyElement> = Vec::new();
        let banner = |ic: Icon, text: gpui::StyledText| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(9.))
                .rounded(px(8.))
                .text_size(px(14.))
                .text_color(c(INK))
                .bg(ca(REFUND_BG))
                .border_1()
                .border_color(ca(0xe8574b8c))
                .child(icon(ic, 16., c(REFUND)))
                .child(div().flex_1().child(text))
        };
        if self.permission.contains("NOT") {
            let key = crate::settings_sec::key_label(&self.binds.toggle);
            let b = banner(Icon::Warn, rich(&tf("banner.inputMonitoring", &[("key", &key)]), None))
                .child(small_button("fixPermission", t("banner.openSystemSettings"), false).on_click(|_, _, _| crate::platform::open_input_monitoring()));
            out.push(b.into_any_element());
        }
        if let Some(v) = self.build.as_ref().map(|b| &b.view) {
            if let Some(stopped) = &v.stopped {
                let mut b = banner(Icon::Pause, rich(stopped, None));
                match v.stopped_fix {
                    Some("resync") => b = b.child(small_button("fixResync", t("nav.resync"), false).on_click(cx.listener(|m, _, _, cx| m.resync(cx)))),
                    Some("log") => {
                        b = b.child(small_button("fixLog", t("banner.chooseLog"), false).on_click(cx.listener(|m, _, window, cx| {
                            m.show(Section::Settings, window, cx);
                            crate::settings_sec::choose_log(m, window, cx);
                        })))
                    }
                    _ => {}
                }
                out.push(b.into_any_element());
            }
            // a later Tree spec the level has reached (Settings: ask first)
            if let Some(o) = &v.spec_offer {
                let b = div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .text_size(px(14.))
                    .text_color(c(INK))
                    .bg(ca(ALLOC_BG))
                    .border_1()
                    .border_color(rgba_of(ALLOC, 0.55))
                    .child(icon(Icon::Trial, 16., c(ALLOC)))
                    .child(div().flex_1().child(rich(&tf("spec.offer", &[("level", &o.level), ("spec", &o.title)]), Some(c(ALLOC)))))
                    .child(button("offerYes", t("spec.switch"), false, false).px(px(12.)).py(px(5.)).text_size(px(13.)).on_click(cx.listener(|m, _, _, cx| {
                        let _ = core::accept_spec_offer(&m.shell);
                        m.load_tree();
                        cx.notify();
                    })))
                    .child(small_button("offerNo", t("spec.notNow"), false).on_click(cx.listener(|m, _, _, cx| {
                        let _ = core::decline_spec_offer(&m.shell);
                        m.load_tree();
                        cx.notify();
                    })));
                out.push(b.into_any_element());
            }
        }
        (!out.is_empty()).then(|| div().flex().flex_col().gap(px(6.)).px(px(16.)).pt(px(10.)).children(out))
    }

    fn whats_new_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.whats_new.is_empty() {
            return None;
        }
        let entries = &self.whats_new;
        let title = tf("whatsnew.titleIn", &[("version", &entries[0].version)]);
        let many = entries.len() > 1;
        let body = div()
            .id("wnBody")
            .px(px(20.))
            .pb(px(4.))
            .max_h(px(420.))
            .overflow_y_scroll()
            .children(entries.iter().map(|e| {
                div()
                    .when(many, |d| d.child(div().mt(px(14.)).mb(px(4.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(c(DIM)).child(format!("v{}", e.version))))
                    .children(e.changes.iter().map(|ch| {
                        div().flex().gap(px(8.)).my(px(5.)).text_size(px(14.5)).line_height(px(21.)).child(div().flex_none().text_color(c(ALLOC)).child("•")).child(div().flex_1().min_w_0().child(rich(&from_markdown(ch), Some(c(INK)))))
                    }))
            }));
        let dialog = panel(div())
            .w(px(520.))
            .shadow_lg()
            .text_color(c(INK))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(20.))
                    .pt(px(14.))
                    .pb(px(10.))
                    .mb(px(8.))
                    .border_b_1()
                    .border_color(c(PANEL_RULE))
                    .child(display(div(), 19.).child(title))
                    .child(div().id("wnX").text_size(px(22.)).text_color(c(DIM)).hover(|s| s.text_color(c(INK))).cursor_pointer().px(px(8.)).child("×").on_click(cx.listener(|m, _, _, cx| m.whats_new_seen(cx)))),
            )
            .child(body)
            .child(div().flex().justify_end().px(px(20.)).pt(px(14.)).pb(px(18.)).child(button("wnOk", t("whatsnew.ok"), false, false).on_click(cx.listener(|m, _, _, cx| m.whats_new_seen(cx)))));
        Some(modal(dialog.into_any_element()))
    }

    fn confirm_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let message = self.confirm.as_ref()?.message.clone();
        let dialog = panel(div())
            .w(px(420.))
            .shadow_lg()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .text_color(c(INK))
            .text_size(px(15.))
            .child(div().child(message))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(button("confirmNo", t("common.cancel"), true, false).on_click(cx.listener(|m, _, _, cx| {
                        m.confirm = None;
                        cx.notify();
                    })))
                    .child(button("confirmOk", "OK", false, false).on_click(cx.listener(|m, _, window, cx| {
                        if let Some(c) = m.confirm.take() {
                            (c.ok)(m, window, cx);
                        }
                        cx.notify();
                    }))),
            );
        Some(modal(dialog.into_any_element()))
    }
}

pub fn modal(dialog: AnyElement) -> AnyElement {
    gpui::deferred(
        div()
            .id("modal")
            .occlude()
            .absolute()
            .inset_0()
            .bg(ca(0x000000a6))
            .flex()
            .items_center()
            .justify_center()
            .child(dialog),
    )
    .with_priority(4)
    .into_any_element()
}

/// The tree data names Ranger's Ascendancy by its id; the game and PoB call it Warden.
pub fn asc_name(n: &str) -> &str {
    if n == "Raider" {
        "Warden"
    } else {
        n
    }
}

fn row_between(label: String, value: String) -> impl IntoElement {
    div().flex().justify_between().gap(px(10.)).child(label).child(div().text_color(c(INK)).font_weight(FontWeight::SEMIBOLD).child(value))
}

pub fn bar(frac: f32) -> impl IntoElement {
    div().h(px(6.)).w_full().flex_1().bg(c(FAINT)).rounded(px(3.)).overflow_hidden().child(div().h_full().w(gpui::relative(frac.clamp(0., 1.))).bg(c(ALLOC)))
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = match self.section.unwrap_or(Section::Build) {
            Section::Tree => crate::sections::tree(self, window, cx).into_any_element(),
            Section::Gems => crate::sections::gems(self, window, cx).into_any_element(),
            Section::Items => crate::sections::items(self, cx).into_any_element(),
            Section::Guide => crate::guide_sec::guide(self, cx).into_any_element(),
            Section::Build => crate::build_sec::build(self, window, cx).into_any_element(),
            Section::Settings => crate::settings_sec::settings(self, cx).into_any_element(),
        };
        let banners = self.banners(cx);
        div()
            .id("main")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_move(cx.listener(|m, _: &MouseMoveEvent, _, cx| {
                let shown = m.tip.read(cx).tip.is_some();
                if shown {
                    m.tip.update(cx, |_, cx| cx.notify());
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c(SCENE))
            .text_color(c(INK))
            .font_family(BODY)
            .text_size(px(15.))
            .line_height(gpui::relative(1.5))
            .child(self.banner(cx))
            .child(self.tabs(cx))
            .child(div().flex_1().flex().flex_col().min_w_0().min_h_0().children(banners).child(body))
            .children(self.whats_new_dialog(cx))
            .children(self.confirm_dialog(cx))
    }
}

/// The window's root: the Main view, cached so a moving tooltip doesn't redraw it, and the tooltip.
pub struct Root {
    pub main: Entity<Main>,
    pub tip: Entity<TipLayer>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut style = gpui::StyleRefinement::default();
        style.size.width = Some(gpui::relative(1.).into());
        style.size.height = Some(gpui::relative(1.).into());
        div().size_full().child(self.main.clone().cached(style)).child(self.tip.clone())
    }
}

pub fn empty_with_build_button(cx: &mut Context<Main>) -> impl IntoElement {
    div().flex_1().flex().items_center().justify_center().child(
        div()
            .max_w(px(440.))
            .p(px(24.))
            .text_color(c(DIM))
            .text_center()
            .flex()
            .flex_col()
            .items_center()
            .child(rich(&t("main.noBuild"), Some(c(ALLOC))))
            .child(button("goBuild", t("main.goToBuild"), false, false).mt(px(14.)).on_click(cx.listener(|m, _, window, cx| m.show(Section::Build, window, cx)))),
    )
}

pub fn empty(text: String) -> impl IntoElement {
    div().flex_1().flex().items_center().justify_center().child(div().max_w(px(440.)).p(px(24.)).text_color(c(DIM)).text_center().child(rich(&text, Some(c(ALLOC)))))
}

#[allow(dead_code)]
pub fn app_quit(cx: &mut App) {
    cx.quit();
}
