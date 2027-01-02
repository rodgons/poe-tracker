// The app's busiest paths, for benches/hot_paths.rs (cargo bench --features bench). Each is
// something the app does as the player plays: on every Client.txt line, point, area change
// or section it draws, or once at launch. Built only with the `bench` feature; not part of
// the app. The fixture is the test build (tests/pohx-rf.txt) half-way through its spec and
// the campaign, with gems imported and a league's prices checked, so every view does the
// work it does for a real player.
use crate::app::{build_view_of, gems_view_of, guide_view_of, items_view_of, panel_view_of, App, AppState, Event, Host};
use crate::locks::Locked;
use crate::{guide, items, pob, poeapi, prices, store, tree};
use serde_json::json;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

const CODE: &str = include_str!("../tests/pohx-rf.txt");
const HEAD: &str = "2026/11/10 12:06:02 3336199872 e63da844 [INFO Client 54611] ";
const SPEC: usize = 1;
const LEAGUE: &str = "Standard";
/// poe.ninja lists a few thousand uniques and gem lines a league; the fixture's table is that size
const FILLER_UNIQUES: usize = 3000;
const FILLER_GEMS: usize = 1500;

fn build() -> &'static pob::Build {
    static BUILD: OnceLock<pob::Build> = OnceLock::new();
    BUILD.get_or_init(|| pob::decode(CODE).expect("the test build"))
}

fn answers() -> &'static (Vec<u8>, Vec<u8>) {
    static ANSWERS: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
    ANSWERS.get_or_init(|| price_answers(build()))
}

fn table() -> &'static prices::Table {
    static TABLE: OnceLock<prices::Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let (uniques, gems) = answers();
        prices::table_from(LEAGUE, &[("UniqueArmour", uniques), ("SkillGem", gems)]).expect("price answers")
    })
}

/// poe.ninja answers holding the build's uniques and gems among many others.
fn price_answers(b: &pob::Build) -> (Vec<u8>, Vec<u8>) {
    let mut uniques = Vec::new();
    for p in b.items.iter().filter_map(|i| items::parse(&i.text)).filter(|p| p.rarity == items::Rarity::Unique) {
        uniques.push(json!({ "name": p.name, "baseType": p.base, "chaosValue": 12.0, "listingCount": 140 }));
        uniques.push(json!({ "name": p.name, "baseType": p.base, "links": 6, "chaosValue": 90.0, "listingCount": 9 }));
    }
    for i in 0..FILLER_UNIQUES {
        uniques.push(json!({ "name": format!("Filler Unique {i}"), "baseType": "Simple Robe", "chaosValue": i as f64, "listingCount": i % 300 }));
    }
    let mut gems = Vec::new();
    let names = b.skill_sets.iter().flat_map(|s| &s.groups).flat_map(|g| &g.gems).map(|g| if g.support { format!("{} Support", g.name) } else { g.name.clone() });
    let names: Vec<String> = names.chain((0..FILLER_GEMS).map(|i| format!("Filler Gem {i}"))).collect();
    for name in names {
        for (level, quality) in [(1, 0), (1, 20), (20, 0), (20, 20)] {
            gems.push(json!({ "name": name, "variant": format!("{level}/{quality}"), "gemLevel": level, "gemQuality": quality, "chaosValue": 2.0, "listingCount": 60 }));
        }
    }
    let wrap = |lines: Vec<serde_json::Value>| serde_json::to_vec(&json!({ "lines": lines })).expect("json");
    (wrap(uniques), wrap(gems))
}

/// The Character's socketed gems: the Skill set's, a quarter of them missing.
fn owned(b: &pob::Build) -> Vec<poeapi::OwnedGem> {
    let Some((set, _)) = crate::gems::choose(b, SPEC, None) else { return Vec::new() };
    let gems = b.skill_sets[set].groups.iter().enumerate().flat_map(|(i, g)| g.gems.iter().map(move |gem| (i, gem)));
    gems.enumerate()
        .filter(|(n, _)| n % 4 != 3)
        .map(|(_, (i, g))| poeapi::OwnedGem {
            name: if g.support { format!("{} Support", g.name) } else { g.name.clone() },
            vaal_base: None,
            support: g.support,
            level: g.level.saturating_sub(2).max(1),
            quality: 0,
            slot: "Body Armour".into(),
            link: i as u32,
            icon: String::new(),
        })
        .collect()
}

fn state_path() -> PathBuf {
    std::env::temp_dir().join(format!("poe-tracker-bench-{}", std::process::id())).join("state.json")
}

/// "Main" half-way through the spec and the campaign, with gems imported and prices checked.
fn app() -> App {
    let b = build();
    let t = tree::tree();
    let plan = tree::Plan::cached(&b.specs[SPEC]).expect("the spec");
    let mut allocated: Vec<u32> = plan.seed(t, plan.nodes.len() / 2, 0).into_iter().collect();
    allocated.sort_unstable();
    let mut saved = store::Saved { build: Some(b.clone()), spec: SPEC, character: "Main".into(), allocated, league: LEAGUE.into(), ..Default::default() };
    saved.ensure_loadout();
    let steps = guide::steps(guide::route(), &guide::Options::default()).len();
    let g = saved.guide_mut();
    g.step = steps / 2;
    g.level = Some(38);
    g.timer = Some(guide::RunTimer { played: 3 * 3600, last: Some(0), act: 5, ends: vec![Some(0), Some(1500), Some(3300), Some(5400), Some(7600)] });
    let mut app = App::new(state_path(), saved, Vec::new());
    app.gems.owned = Some(owned(b));
    app.gems.resists = Some([40, 35, 30, -20]);
    app.gems.at = Some(0);
    app.prices.table = Some(table().clone());
    app
}

/// Lines Client.txt is mostly made of, none of which the app acts on.
const NOISE: [&str; 6] = [
    "[DEBUG Client 54611] Got Instance Details from login server",
    "[INFO Client 54611] Connecting to instance server at 192.0.2.1:6112",
    "[INFO Client 54611] #Someone: WTS Tabula Rasa 5c, pm me",
    "[INFO Client 54611] @From Trader: Hi, I would like to buy your Tabula Rasa listed for 5 chaos in Standard",
    "[DEBUG Client 54611] [SHADER] Delay: OFF",
    "[INFO Client 54611] : You have entered The Coast.",
];

/// A stretch of play from a game start: area changes along the guide, the spec's next points
/// taken, level-ups, and the log's usual noise between them.
fn session(app: &App) -> Vec<String> {
    let t = tree::tree();
    let b = build();
    let plan = tree::Plan::cached(&b.specs[SPEC]).expect("the spec");
    let have: HashSet<u32> = app.saved.allocated.iter().copied().collect();
    let points: Vec<u32> = plan.order(t, &have).into_iter().filter(|n| t.nodes.get(n).is_some_and(|n| n.kind != "mastery") && t.log_id(*n).is_some()).take(20).collect();
    let route = guide::route();
    let steps = guide::steps(route, &app.saved.guide_progress().options);
    let mut zones = steps.iter().skip(app.saved.guide_progress().step).filter_map(|s| s.to.clone());
    let mut lines = vec!["2026/11/10 12:00:00 ***** LOG FILE OPENING *****".to_string()];
    for (i, hash) in points.iter().enumerate() {
        if let Some(zone) = zones.next() {
            let level = route.areas.get(&zone).map_or(30, |a| a.level);
            lines.push(format!("2026/11/10 12:{:02}:00 1 a [DEBUG Client 54611] Generating level {level} area \"{zone}\" with seed 1", i + 1));
        }
        lines.extend(NOISE.iter().map(|n| format!("2026/11/10 12:06:02 3336199872 e63da844 {n}")));
        lines.push(format!("{HEAD}Successfully allocated passive skill id: {}, name: {}", t.log_id(*hash).unwrap_or_default(), t.nodes[hash].name));
        if i % 5 == 4 {
            lines.push(format!("{HEAD}: Main (Witch) is now level {}", 39 + i / 5));
        }
    }
    lines
}

/// Everything a benchmark needs, made once.
pub struct Fixture {
    app: App,
    log: Vec<String>,
    session: Vec<String>,
}

impl Default for Fixture {
    fn default() -> Self {
        Fixture::new()
    }
}

impl Fixture {
    pub fn new() -> Fixture {
        let app = app();
        let session = session(&app);
        // a long log: the session's lines among many more of the usual noise
        let log = (0..10_000).map(|i| match i % 10 {
            0 => session[(i / 10) % session.len()].clone(),
            n => format!("2026/11/10 12:06:02 3336199872 e63da844 {}", NOISE[n % NOISE.len()]),
        });
        Fixture { log: log.collect(), session, app }
    }

    /// Reading Client.txt: every line the game writes goes through this.
    pub fn parse_log(&self) -> usize {
        self.log.iter().filter_map(|l| crate::clientlog::parse(l)).count()
    }

    pub fn session(&self) -> &[String] {
        &self.session
    }

    /// The Corner panel's view, as sent on every point taken.
    pub fn panel_view(&self) -> usize {
        serde_json::to_vec(&panel_view_of(&self.app)).map_or(0, |v| v.len())
    }

    /// The Tree section and build banner.
    pub fn tree_section(&self) -> usize {
        serde_json::to_vec(&build_view_of(&self.app)).map_or(0, |v| v.len())
    }

    /// The Guide section (`current`: the Guide panel's one step), on every area change.
    pub fn guide_view(&self, current: bool) -> usize {
        serde_json::to_vec(&guide_view_of(&self.app, current)).map_or(0, |v| v.len())
    }

    /// The Gems section with the imported gems and their prices.
    pub fn gems_view(&self) -> usize {
        serde_json::to_vec(&gems_view_of(&self.app)).map_or(0, |v| v.len())
    }

    /// The Items section with its Trade links and prices.
    pub fn items_view(&self) -> usize {
        serde_json::to_vec(&items_view_of(&self.app)).map_or(0, |v| v.len())
    }

    /// The order the spec's points are suggested in, worked out afresh (as for a new build).
    pub fn order_spec(&self) -> usize {
        let t = tree::tree();
        let plan = tree::Plan::new(t, &build().specs[SPEC]).expect("the spec");
        let have: HashSet<u32> = self.app.saved.allocated.iter().copied().collect();
        plan.order(t, &have).len()
    }

    /// What the app writes to disk on every point, level and Guide step.
    pub fn serialize_state(&self) -> usize {
        serde_json::to_vec(&self.app.saved).map_or(0, |v| v.len())
    }

    /// Reading poe.ninja's answers into a price table (Check prices).
    pub fn price_table(&self) -> usize {
        let (uniques, gems) = answers();
        prices::table_from(LEAGUE, &[("UniqueArmour", uniques), ("SkillGem", gems)]).map_or(0, |t| t.is_empty() as usize)
    }
}

/// Decoding a pasted build (Load build).
pub fn decode_build() -> usize {
    pob::decode(CODE).map_or(0, |b| b.specs.len())
}

/// Reading the bundled passive tree, at launch.
pub fn load_tree() -> usize {
    serde_json::from_str::<tree::Tree>(include_str!("../data/tree.json")).map_or(0, |t| t.nodes.len())
}

/// Reading the bundled Leveling guide route, at launch.
pub fn load_route() -> usize {
    serde_json::from_str::<guide::Route>(include_str!("../data/route.json")).map_or(0, |r| r.areas.len())
}

/// A shell with no windows. It serializes what it's told, as sending it to a window would.
#[derive(Clone)]
pub struct Shell(Arc<AppState>);

impl Host for Shell {
    fn state(&self) -> &AppState {
        &self.0
    }
    fn emit(&self, event: Event) {
        let sent = match event {
            Event::Plan(view) => serde_json::to_vec(&view),
            Event::Loadouts(list) => serde_json::to_vec(&list),
            _ => serde_json::to_vec(&()),
        };
        std::hint::black_box(sent.map_or(0, |v| v.len()));
    }
    fn open_main(&self, _: Option<&'static str>) {}
}

/// A shell holding the fixture's state, for replaying the session through the log handler.
pub fn install() -> Shell {
    Shell(Arc::new(Mutex::new(app())))
}

/// Puts the state back as `install` made it, so each replay starts from the same place.
pub fn reset(shell: &Shell) {
    *shell.state().locked() = app();
}

/// Feeds lines to the log handler, as following Client.txt does: parse, apply, save, redraw.
pub fn replay(shell: &Shell, lines: &[String]) {
    for line in lines {
        crate::app::on_log_line(shell, line);
    }
}

/// The session's effect, to check a benchmark measured real work: points now taken.
pub fn taken(shell: &Shell) -> usize {
    shell.state().locked().saved.allocated.len()
}
