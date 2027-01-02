// Bombadil's hands on the app: it plays POE Tracker with no windows (pnpm fuzz; the rules it
// checks are in tests/fuzz/app.spec.ts, and docs/adr/0013 says why it's done this way).
//
// Bombadil starts one of these per run and talks JSON lines over stdin and stdout (its external
// driver protocol, version 0). Each action is either a line the game writes to Client.txt or
// something the player does in a window; both go through the same `core::app` functions the GPUI
// shell calls. After each one the driver reports what the app now knows and shows.
//
// It never touches the network or the player's own files: no account is ever set, builds are
// only loaded from the bundled test code, and the config folder is a temporary one.
use poe_tracker_core::app::{self, App, AppState, Event, Host, SaveSetup};
use poe_tracker_core::locks::Locked;
use poe_tracker_core::{clientlog, guide, store, tree};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const CODE: &str = include_str!("../tests/pohx-rf.txt");
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Who the log can name: two the player may make Loadouts for, and a stranger in the party.
/// The empty one is a Loadout linked to no Character.
const WHO: [&str; 4] = ["Main", "Alt", "Friend", ""];

#[derive(Deserialize, Debug)]
enum Action {
    // ---- what the game writes ----
    /// the spec's `nth` point still to take (main tree, then Ascendancy)
    TakePoint { nth: usize },
    /// any point of the whole tree, on the spec or not
    TakeAnyPoint { nth: usize },
    /// a refund click on the `nth` Allocated node
    ClickRefund { nth: usize },
    LevelUp { who: usize, level: u32 },
    Die { who: usize },
    /// the area the current Guide step ends with, `after` seconds later
    EnterNext { after: u64 },
    EnterAny { nth: usize, after: u64 },
    /// an area of act `act` (11: the Epilogue, which ends a run)
    EnterAct { act: u8, nth: usize, after: u64 },
    /// the Twilight Strand: where a whole run starts
    EnterStart { after: u64 },
    GameStarted {},
    /// someone else's chat message
    Chat { channel: String, text: String },
    // ---- what the player does ----
    OpenEditor { mode: String, index: usize },
    LoadBuild {},
    LoadText { text: String },
    Save { create: bool, keep: bool, who: usize, name: String, spec: usize, taken: usize, asc_taken: usize },
    CloseEditor {},
    SwitchLoadout { index: usize },
    DeleteLoadout { index: usize },
    CopyCode { index: usize },
    /// imports the code last copied
    ImportCode {},
    ImportText { text: String },
    SetSpec { spec: usize },
    AcceptOffer {},
    DeclineOffer {},
    SetSkillSet { set: Option<usize> },
    SetItemSet { set: Option<usize> },
    SetPoints { points: usize },
    SpecAuto { on: bool },
    RunTimer { on: bool },
    ResetTimer {},
    Language { tag: Option<String> },
    JumpGuide { step: usize },
    CompleteAct { act: u8 },
    Bandit { bandit: guide::Bandit },
    TickTrial { nth: usize, done: bool },
    TickAfter { nth: usize, done: bool },
    /// quit and open the app again
    Restart {},
}

#[derive(Clone)]
struct Shell(Arc<AppState>);

impl Host for Shell {
    fn state(&self) -> &AppState {
        &self.0
    }
    fn emit(&self, _: Event) {}
    fn open_main(&self, _: Option<&'static str>) {}
}

/// The followed Character when the game (or the app) started, before the log said who plays.
#[derive(Clone)]
struct Start {
    character: String,
    allocated: Vec<u32>,
    step: usize,
}

struct Driver {
    shell: Shell,
    path: PathBuf,
    /// the log's clock, seconds since 2026/11/10 00:00:00
    clock: u64,
    copied: Option<String>,
    start: Option<Start>,
    /// the game (or the app) started and the log hasn't said since who plays
    unsettled: bool,
}

fn launch(path: &Path) -> App {
    let mut app = app::launch(path.to_path_buf(), VERSION);
    // as if Client.txt was found: nothing looks for the player's own
    app.watching = Some(PathBuf::from("Client.txt"));
    app
}

fn sorted(mut v: Vec<u32>) -> Vec<u32> {
    v.sort_unstable();
    v
}

/// The id the game logs for a node (the tree keeps them the other way round).
fn log_id(node: u32) -> Option<&'static str> {
    static IDS: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut ids: Vec<(&str, u32)> = tree::tree().ids.iter().map(|(id, n)| (id.as_str(), *n)).collect();
        ids.sort_unstable();
        ids.into_iter().map(|(id, n)| (n, id)).collect()
    })
    .get(&node)
    .copied()
}

/// The same value with every object's keys in order, so equal states read the same.
fn canonical(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let m: BTreeMap<String, Value> = m.into_iter().map(|(k, v)| (k, canonical(v))).collect();
            Value::Object(m.into_iter().collect::<Map<_, _>>())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(canonical).collect()),
        v => v,
    }
}

/// A fingerprint of everything the app keeps between runs.
fn digest(saved: &store::Saved) -> String {
    let text = canonical(serde_json::to_value(saved).expect("state")).to_string();
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

impl Driver {
    fn new(path: PathBuf) -> Driver {
        let shell = Shell(Arc::new(Mutex::new(launch(&path))));
        let d = Driver { shell, path, clock: 0, copied: None, start: None, unsettled: false };
        // the first run's setup, as the player does it: paste the build, name the Character
        app::load_build(&d.shell, CODE.trim().to_string()).expect("the test build");
        let form = SaveSetup { name: "First".into(), create: false, keep: false, spec: 1, account: String::new(), character: "Main".into(), taken: Some(3), asc_taken: Some(0) };
        app::save_setup(&d.shell, form).expect("the first Loadout");
        d
    }

    fn stamp(&self) -> String {
        let (day, s) = (self.clock / 86400, self.clock % 86400);
        // 28-day months: only differences matter, and the days stay real ones
        let (month, day) = (day / 28, day % 28 + 1);
        format!("{}/{:02}/{day:02} {:02}:{:02}:{:02}", 2026 + month / 12, month % 12 + 1, s / 3600, s / 60 % 60, s % 60)
    }

    fn log(&self, message: &str) {
        app::on_log_line(&self.shell, &format!("{} 3336199872 e63da844 [INFO Client 54611] {message}", self.stamp()));
    }

    /// Writes the log line for taking or refunding a node. Masteries log their effect first.
    fn log_node(&self, verb: &str, id: u32) -> Result<(), String> {
        let t = tree::tree();
        let node = t.node(id).ok_or("no such node")?;
        let log_id = log_id(id).ok_or("the game logs no id for it")?;
        if node.kind == "mastery" {
            self.log(&format!("Successfully {verb} mastery effect id: 1, mastery: {log_id}, name: {}", node.name));
        } else {
            self.log(&format!("Successfully {verb} passive skill id: {log_id}, name: {}", node.name));
        }
        Ok(())
    }

    fn enter(&mut self, area: String, after: u64) -> Value {
        self.clock += after;
        let route = guide::route();
        let level = route.areas.get(&area).map_or(1, |a| a.level);
        self.log(&format!("Generating level {level} area \"{area}\" with seed 1"));
        json!({ "area": area, "after": after })
    }

    /// Remembers the followed Character as it is, unless an earlier start is still unsettled:
    /// what the log did since that one counts as well.
    fn note_start(&mut self) {
        if !std::mem::replace(&mut self.unsettled, true) {
            let st = self.shell.0.locked();
            let s = &st.saved;
            self.start = Some(Start { character: s.character.clone(), allocated: sorted(s.allocated.clone()), step: s.guide_progress().step });
        }
    }

    /// Does one action. Ok holds what it came to (the node, the area…), Err why the app refused.
    fn apply(&mut self, action: Action) -> Result<Value, String> {
        use Action::*;
        let h = self.shell.clone();
        let t = tree::tree();
        // the player changed something by hand since the game started: what the log did before
        // can't be told apart from it any more, so the spec doesn't ask
        let by_game = matches!(action, TakePoint { .. } | TakeAnyPoint { .. } | ClickRefund { .. } | LevelUp { .. } | Die { .. } | EnterNext { .. } | EnterAny { .. } | EnterAct { .. } | EnterStart { .. } | GameStarted {} | Chat { .. } | Restart {});
        if !by_game {
            self.start = None;
        }
        let none = Ok(Value::Null);
        match action {
            TakePoint { nth } => {
                let id = {
                    let st = h.0.locked();
                    let b = app::build_view_of(&st).ok_or("no build")?;
                    let left: Vec<u32> = b.points.iter().chain(&b.asc_points).filter(|p| !p.taken).map(|p| p.id).collect();
                    *left.get(nth % left.len().max(1)).ok_or("the spec is complete")?
                };
                self.log_node("allocated", id)?;
                Ok(json!({ "node": id }))
            }
            TakeAnyPoint { nth } => {
                let mut all: Vec<u32> = t.nodes.keys().chain(t.asc.keys()).copied().filter(|n| t.knows(*n) && log_id(*n).is_some()).collect();
                all.sort_unstable();
                let id = all[nth % all.len()];
                self.log_node("allocated", id)?;
                Ok(json!({ "node": id }))
            }
            ClickRefund { nth } => {
                let have = sorted(h.0.locked().saved.allocated.clone());
                let id = *have.get(nth % have.len().max(1)).ok_or("nothing is allocated")?;
                self.log_node("unallocated", id)?;
                Ok(json!({ "node": id }))
            }
            LevelUp { who, level } => {
                let who = WHO[who % 3];
                self.log(&format!(": {who} (Marauder) is now level {level}"));
                Ok(json!({ "who": who, "level": level }))
            }
            Die { who } => {
                let who = WHO[who % 3];
                self.log(&format!(": {who} has been slain."));
                Ok(json!({ "who": who }))
            }
            EnterNext { after } => {
                let progress = h.0.locked().saved.guide_progress();
                let steps = guide::steps(guide::route(), &progress.options);
                let area = steps.iter().skip(progress.step).find_map(|s| s.to.clone()).ok_or("the campaign is done")?;
                Ok(self.enter(area, after))
            }
            EnterAny { nth, after } => {
                let mut areas: Vec<&String> = guide::route().areas.keys().collect();
                areas.sort();
                let area = areas[nth % areas.len()].clone();
                Ok(self.enter(area, after))
            }
            EnterAct { act, nth, after } => {
                let mut areas: Vec<&String> = guide::route().areas.iter().filter(|(_, a)| a.act == act).map(|(id, _)| id).collect();
                areas.sort();
                let area = (*areas.get(nth % areas.len().max(1)).ok_or("no such act")?).clone();
                Ok(self.enter(area, after))
            }
            EnterStart { after } => Ok(self.enter("1_1_1".into(), after)),
            GameStarted {} => {
                self.note_start();
                app::on_log_line(&h, &format!("{} ***** LOG FILE OPENING *****", self.stamp()));
                none
            }
            Chat { channel, text } => {
                self.log(&format!("{channel}Someone: {text}"));
                none
            }
            OpenEditor { mode, index } => app::open_editor(&h, &mode, index).map(|s| json!({ "name": s.name, "character": s.character })),
            LoadBuild {} => app::load_build(&h, CODE.trim().to_string()).map(|l| json!({ "specs": l.specs.len() })),
            LoadText { text } => {
                // a link would be fetched
                if text.contains("pobb.in") || text.contains("pastebin") {
                    return Err("a link".into());
                }
                app::load_build(&h, text).map(|_| Value::Null)
            }
            Save { create, keep, who, name, spec, taken, asc_taken } => {
                let who = WHO[who % 4];
                // `taken` is always given: without it the app imports from pathofexile.com
                let form = SaveSetup { name: name.clone(), create, keep, spec, account: String::new(), character: who.into(), taken: Some(taken), asc_taken: Some(asc_taken) };
                app::save_setup(&h, form)?;
                Ok(json!({ "create": create, "keep": keep, "who": who, "name": name.trim(), "spec": spec, "taken": taken }))
            }
            CloseEditor {} => {
                app::close_editor(&mut h.0.locked());
                none
            }
            SwitchLoadout { index } => app::switch_loadout(&h, index).map(|()| json!({ "index": index })),
            DeleteLoadout { index } => app::delete_loadout(&h, index).map(|()| json!({ "index": index })),
            CopyCode { index } => {
                self.copied = Some(app::loadout_code(&h, index)?);
                none
            }
            ImportCode {} => {
                let code = self.copied.clone().ok_or("nothing copied")?;
                app::import_loadout_code(&h, &code).map(|name| json!({ "name": name }))
            }
            ImportText { text } => app::import_loadout_code(&h, &text).map(|_| Value::Null),
            SetSpec { spec } => app::set_spec(&h, spec).map(|()| json!({ "spec": spec })),
            AcceptOffer {} => app::accept_spec_offer(&h).map(|()| Value::Null),
            DeclineOffer {} => app::decline_spec_offer(&h).map(|()| Value::Null),
            SetSkillSet { set } => app::set_skill_set(&h, set).map(|()| json!({ "set": set })),
            SetItemSet { set } => app::set_item_set(&h, set).map(|()| json!({ "set": set })),
            SetPoints { points } => app::set_points(&h, points).map(|_| json!({ "points": points })),
            SpecAuto { on } => app::set_spec_auto(&h, on).map(|_| json!({ "on": on })),
            RunTimer { on } => app::set_run_timer(&h, on).map(|_| json!({ "on": on })),
            ResetTimer {} => app::guide_timer_reset(&h).map(|()| Value::Null),
            Language { tag } => app::set_language(&h, tag).map(|lang| json!({ "lang": lang })),
            JumpGuide { step } => app::guide_jump(&h, step).map(|()| json!({ "step": step })),
            CompleteAct { act } => app::guide_complete_act(&h, act).map(|()| json!({ "act": act })),
            Bandit { bandit } => app::guide_options(&h, guide::Options { bandit }).map(|()| json!({ "bandit": bandit })),
            TickTrial { nth, done } => {
                let trials = guide::trials(guide::route());
                let area = &trials[nth % trials.len()].area;
                app::guide_trial(&h, area, done).map(|()| json!({ "area": area, "done": done }))
            }
            TickAfter { nth, done } => {
                let id = app::AFTER[nth % app::AFTER.len()];
                app::guide_after(&h, id, done).map(|()| json!({ "id": id, "done": done }))
            }
            Restart {} => {
                store::flush();
                *h.0.locked() = launch(&self.path);
                // what there was to undo isn't kept between runs (docs/adr/0008): a start afresh
                self.unsettled = false;
                self.note_start();
                none
            }
        }
    }

    /// What the app knows and shows, drawing every view on the way as its windows would.
    fn state(&self) -> Value {
        let st = self.shell.0.locked();
        let build = app::build_view_of(&st);
        let guide_view = app::guide_view_of(&st, false);
        let gems = app::gems_view_of(&st);
        let items = app::items_view_of(&st);
        let setup = app::current_setup_of(&st);
        // the snapshots as the next switch would write them
        let mut saved = st.saved.clone();
        saved.stash();
        let progress = saved.guide_progress();
        let characters: BTreeMap<&str, Value> = WHO[..3]
            .iter()
            .filter_map(|who| {
                let key = who.to_lowercase();
                let (points, g) = (saved.tracked(who), saved.guide.get(&key));
                (points.is_some() || g.is_some()).then(|| {
                    let g = g.cloned().unwrap_or_default();
                    (*who, json!({ "allocated": points.map(|p| sorted(p.allocated)), "step": g.step, "level": g.level, "bandit": g.options.bandit, "after": g.after_done, "deaths": g.deaths.iter().sum::<u32>() }))
                })
            })
            .collect();
        let loadouts: Vec<Value> = saved
            .loadouts
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let points = if l.character.is_empty() { Some(l.allocated.clone()) } else { saved.tracked(&l.character).map(|c| c.allocated) };
                json!({ "name": store::loadout_name(l), "character": l.character, "spec": l.spec, "active": i == saved.active, "allocated": points.map(sorted) })
            })
            .collect();
        json!({
            "digest": digest(&saved),
            "character": saved.character,
            "playing": st.playing,
            "paused": st.paused_for().is_some(),
            "allocated": sorted(saved.allocated.clone()),
            "pending": sorted(st.refunding.clone()),
            "editor": { "open": st.editor_epoch.is_some(), "loaded": st.pending.is_some() },
            "start": self.start.as_ref().map(|s| json!({ "character": s.character, "allocated": s.allocated, "step": s.step })),
            "copied": self.copied.is_some(),
            "characters": characters,
            "loadouts": loadouts,
            "spec": saved.spec,
            "specs": setup.specs.iter().map(|s| json!({ "title": s.title, "points": s.points, "asc_points": s.asc_points })).collect::<Vec<_>>(),
            "tree": build.as_ref().map(|b| {
                let mut numbers: Vec<usize> = b.view.nodes.iter().map(|n| n.i).filter(|i| *i != 0).collect();
                numbers.sort_unstable();
                let ids = |kind: &str| { let mut v: Vec<_> = b.view.nodes.iter().filter(|n| n.s == kind).collect(); v.sort_by_key(|n| (n.i, n.id)); v.iter().map(|n| n.id).collect::<Vec<_>>() };
                let left: HashSet<u32> = b.points.iter().filter(|p| !p.taken).map(|p| p.id).collect();
                json!({
                    "done": b.view.done, "total": b.view.total, "next": ids("next"), "numbers": numbers,
                    "taken": ids("alloc"), "refunds": ids("refund"), "left": left.len(),
                    "asc": b.view.asc.as_ref().map(|a| json!({ "done": a.done, "total": a.total })),
                    "offer": b.view.spec_offer,
                })
            }),
            "declined": progress.declined_specs,
            "settings": { "points": saved.points, "auto": setup.spec_auto, "run_timer": setup.run_timer },
            "guide": {
                "step": guide_view.step, "total": guide_view.total, "level": guide_view.level,
                "act": guide_view.steps.get(guide_view.step).map(|s| s.act),
                "trials": progress.trials,
                "after": guide_view.after,
                "timer": progress.timer.as_ref().map(|t| json!({ "played": t.played, "idle": t.last.map(|l| self.now().saturating_sub(l)) })),
                "shown": guide_view.timer.is_some(),
            },
            "best_acts": saved.best_acts,
            "best_run": saved.best_run.last().copied().flatten().zip(saved.best_run.first().copied().flatten()).map(|(end, start)| end - start),
            "splits": app::splits_file(&st).is_some(),
            "gems": gems.map(|g| json!({ "sets": g.skill_sets.len(), "set": g.skill_set })),
            "items": items.map(|i| json!({ "sets": i.item_sets.len(), "set": i.item_set })),
        })
    }

    /// The log's clock as the app reads it.
    fn now(&self) -> u64 {
        clientlog::time_of(&self.stamp()).expect("a log time")
    }
}

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{v}").and_then(|()| out.flush()).expect("Bombadil hung up");
}

/// Runs `f`; a panic comes back as its message. The app outlives one (core/src/locks.rs), so a
/// player would only see something stuck: here it's reported.
fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panicked".into()))
}

/// Sends the state after an action, with what the action came to.
fn report(d: &Driver, mut last: Value, mut panic: Option<String>) {
    let mut state = caught(|| d.state()).unwrap_or_else(|e| {
        panic.get_or_insert(format!("drawing: {e}"));
        json!({})
    });
    last["panic"] = json!(panic);
    state["last"] = last;
    send(&json!({ "type": "state", "state": state }));
}

fn main() {
    // in the folder given, which scripts/fuzz.mjs clears: Bombadil may kill a run at its time limit
    let root = std::env::args_os().nth(1).map_or_else(std::env::temp_dir, PathBuf::from);
    let dir = root.join(format!("poe-tracker-fuzz-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut d = Driver::new(dir.join("settings.json"));
    send(&json!({ "type": "initialized", "protocol": 0, "name": "poe-tracker" }));
    report(&d, json!({ "action": "Launch", "ok": true, "got": null }), None);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let msg: Value = serde_json::from_str(&line).expect("a message from Bombadil");
        if msg["type"] == "terminate" {
            break;
        }
        let name = msg["action"].as_object().and_then(|o| o.keys().next().cloned()).unwrap_or_default();
        let action: Action = match serde_json::from_value(msg["action"].clone()) {
            Ok(a) => a,
            Err(e) => {
                send(&json!({ "type": "error", "message": format!("{name}: {e}") }));
                break;
            }
        };
        let (got, panic) = match caught(|| d.apply(action)) {
            Ok(got) => (got, None),
            Err(e) => (Err(e.clone()), Some(format!("{name}: {e}"))),
        };
        let last = match got {
            Ok(got) => json!({ "action": name, "ok": true, "got": got }),
            Err(e) => json!({ "action": name, "ok": false, "error": e }),
        };
        let took = last["ok"] == true;
        report(&d, last, panic);
        // the log said who plays (or the player did, by saving): the next start is a new one
        if took && (name == "LevelUp" || name == "Save") {
            d.start = None;
            d.unsettled = false;
        }
    }
    store::flush();
    let _ = std::fs::remove_dir_all(dir);
}
