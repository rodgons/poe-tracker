// The Leveling guide: the campaign route (bundled by scripts/extract_route.py: our own act
// files in Cyclon's order where written, exile-leveling's elsewhere), cut into Guide steps that each end with the area to enter next. Entering that area, or a
// later step's area, moves the guide on; nothing moves it back except the player.
use crate::locks::Locked;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// One piece of a route line: plain text, or a fragment like ["enter", "1_1_2"].
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
enum RawPart {
    Text(String),
    Fragment(Vec<String>),
}

#[derive(Deserialize)]
struct RawLine {
    act: u8,
    /// the innermost #ifdef (true) or #ifndef (false) around the line
    when: Option<(String, bool)>,
    parts: Vec<RawPart>,
    subs: Vec<Vec<RawPart>>,
    /// the page of Cyclon's guide for this line's step
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Deserialize)]
pub struct Area {
    pub name: String,
    /// the monster level, which sets the experience penalty
    pub level: u32,
    pub town: bool,
    #[serde(default)]
    pub act: u8,
}

/// What one way of finishing a quest offers: a gem to take as the reward (by the
/// classes that may take it) and gems the NPC sells from then on.
#[derive(Deserialize)]
struct Offer {
    npc: String,
    take: HashMap<String, Vec<String>>,
    buy: HashMap<String, Buy>,
}

#[derive(Deserialize)]
struct Buy {
    classes: Vec<String>,
    npc: String,
}

#[derive(Deserialize)]
struct Quest {
    name: String,
    /// in the game's order, which decides the gem a hand-in gives
    offers: Vec<(String, Offer)>,
    /// "skill" (a Book of Skill: passive points) or "regrets" (a Book of Regrets: respec points)
    #[serde(default)]
    book: Option<String>,
    /// passive points a hand-in gives without a Book of Skill (killing all bandits: 2)
    #[serde(default)]
    points: u8,
}

#[derive(Deserialize)]
struct GemInfo {
    name: String,
}

#[derive(Deserialize)]
pub struct Route {
    /// the exile-leveling commit the route came from
    pub source: String,
    /// the acts written after Cyclon's guide, each with the page it follows
    #[serde(default)]
    pub cyclon: HashMap<String, String>,
    lines: Vec<RawLine>,
    pub areas: HashMap<String, Area>,
    quests: HashMap<String, Quest>,
    gems: HashMap<String, GemInfo>,
    /// Path of Building gem ids that differ from the game's
    remap: HashMap<String, String>,
    /// Vaal and Awakened gems → the plain gem a quest gives
    vaal: HashMap<String, String>,
    awakened: HashMap<String, String>,
    /// each class's starting gem and first-chest gem
    characters: HashMap<String, (String, String)>,
}

pub fn route() -> &'static Route {
    static ROUTE: OnceLock<Route> = OnceLock::new();
    ROUTE.get_or_init(|| serde_json::from_str(include_str!("../data/route.json")).expect("bundled route"))
}

/// Which Act 2 bandit the player helps, or none (kill them all).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bandit {
    #[default]
    Kill,
    Oak,
    Kraityn,
    Alira,
}

/// The route's switches, kept per Character. (A League start switch, saved by older
/// versions, is ignored: the route is Cyclon's one route for every character.)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub bandit: Bandit,
}

impl Options {
    fn defines(&self, symbol: &str) -> bool {
        match symbol {
            "BANDIT_KILL" => self.bandit == Bandit::Kill,
            "BANDIT_OAK" => self.bandit == Bandit::Oak,
            "BANDIT_KRAITYN" => self.bandit == Bandit::Kraityn,
            "BANDIT_ALIRA" => self.bandit == Bandit::Alira,
            _ => false,
        }
    }
}

/// One piece of a line as the panels show it. `kind` is the fragment kind ("enter",
/// "kill", "quest", "dir"…) or "text"; `text` is what to print (an area or quest name
/// for ids, the degrees for "dir").
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: String,
    pub text: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct Line {
    pub parts: Vec<Part>,
    /// hints under the line
    pub subs: Vec<Vec<Part>>,
    /// the Build's gems to take or buy at this line's quest hand-ins
    pub gems: Vec<GemPick>,
    /// the player may skip it
    pub optional: bool,
    /// passive points from this line's quest hand-ins
    pub points: u8,
    /// a hand-in on this line gives respec points
    pub respec: bool,
    /// searches to paste into the NPC's shop window that find every gem to buy here,
    /// each within the game's 50 characters; empty for fewer than two gems to buy
    pub shop: Vec<String>,
    /// the quests handed in on this line, with the reward offers they count
    #[serde(skip)]
    quests: Vec<(String, Vec<String>)>,
}

/// A gem of the Build to collect at a quest hand-in.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct GemPick {
    /// the name to search for in the game ("Added Fire Damage Support")
    pub name: String,
    /// bought from the NPC rather than taken as the quest reward
    pub buy: bool,
    pub npc: String,
    /// the Character already has it in a worn item
    pub socketed: bool,
}

/// What the gem lines need to know about the Build and the Character.
pub struct GemPlan {
    /// the Character's base class ("Witch")
    pub class: String,
    /// the Build's gems as quest-reward ids, in the Build's order, each once
    pub wanted: Vec<String>,
    /// lowercased names of the gems in the Character's worn items
    pub socketed: HashSet<String>,
}

impl Route {
    /// The quest-reward id for a Path of Building gem: PoB's id put right, Vaal and
    /// Awakened gems as the gem a quest gives. Builds saved before gem ids were kept
    /// go by name.
    pub fn reward_id(&self, pob_id: &str, name: &str) -> Option<String> {
        if pob_id.is_empty() {
            let support = format!("{name} Support");
            return self.gems.iter().find(|(_, g)| g.name == name || g.name == support).map(|(id, _)| id.clone());
        }
        let mut id = self.remap.get(pob_id).map_or(pob_id, String::as_str);
        id = self.vaal.get(id).map_or(id, String::as_str);
        id = self.awakened.get(id).map_or(id, String::as_str);
        Some(id.to_string())
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct Step {
    pub act: u8,
    pub lines: Vec<Line>,
    /// the area id whose entry completes the step; None for the route's last lines
    pub to: Option<String>,
    pub to_name: Option<String>,
    /// the page of Cyclon's guide about the step's zone
    pub notes: Option<String>,
    /// a Town visit: spent in town (the step before ends there), numbered within its act
    pub town_visit: Option<u32>,
}

/// A part, and after a quest hand-in, who to hand it to ("to Bestel"), from the offers the
/// line counts. Quests with no reward offer (Corpus Malachus) name nobody.
fn with_npc(route: &Route, raw: &RawPart) -> Vec<Part> {
    let mut out = vec![part(route, raw)];
    if let RawPart::Fragment(f) = raw {
        if let (Some("quest"), Some(quest)) = (f.first().map(String::as_str), f.get(1).and_then(|id| route.quests.get(id))) {
            let chosen = &f[2..];
            let npc = quest.offers.iter().filter(|(id, _)| chosen.is_empty() || chosen.contains(id)).map(|(_, o)| &o.npc).find(|n| !n.is_empty());
            if let Some(npc) = npc {
                out.push(Part { kind: "text".into(), text: " to ".into() });
                out.push(Part { kind: "npc".into(), text: npc.clone() });
            }
        }
    }
    out
}

fn part(route: &Route, raw: &RawPart) -> Part {
    let area = |id: &str| route.areas.get(id).map_or_else(|| id.to_string(), |a| a.name.clone());
    let (kind, text) = match raw {
        RawPart::Text(t) => ("text".to_string(), t.clone()),
        RawPart::Fragment(f) => {
            let kind = f[0].clone();
            let arg = f.get(1).map(String::as_str);
            let text = match (kind.as_str(), arg) {
                ("enter" | "area", Some(id)) | ("waypoint", Some(id)) => area(id),
                ("waypoint" | "waypoint_get", _) => "Waypoint".into(),
                ("quest", Some(id)) => route.quests.get(id).map_or_else(|| id.to_string(), |q| q.name.clone()),
                ("logout", _) => "Logout".into(),
                ("portal", Some("set")) => "Set a portal".into(),
                ("portal", _) => "Take the portal".into(),
                ("trial", _) => "Trial of Ascendancy".into(),
                ("ascend", Some(lab)) => {
                    let lab = match lab {
                        "normal" => "the Labyrinth",
                        "cruel" => "the Cruel Labyrinth",
                        "merciless" => "the Merciless Labyrinth",
                        other => other,
                    };
                    format!("Ascend in {lab}")
                }
                ("crafting", _) => "Crafting recipe".into(),
                (_, Some(arg)) => arg.to_string(),
                (_, None) => kind.clone(),
            };
            (kind, text)
        }
    };
    Part { kind, text }
}

/// The route for these switches, in Guide steps. A step runs up to and including the
/// line that enters the next area.
pub fn steps(route: &Route, options: &Options) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut lines = Vec::new();
    let mut notes = None;
    let mut act = 1;
    for raw in &route.lines {
        // a step's page holds even when the line naming it is switched off
        if raw.notes.is_some() {
            notes.clone_from(&raw.notes);
        }
        if let Some((symbol, wanted)) = &raw.when {
            if options.defines(symbol) != *wanted {
                continue;
            }
        }
        // a step belongs to the act it starts in (Merveil's step ends in Act 2's first zone)
        if lines.is_empty() {
            act = raw.act;
        }
        let enters = raw.parts.iter().rev().find_map(|p| match p {
            RawPart::Fragment(f) if f[0] == "enter" => f.get(1).cloned(),
            _ => None,
        });
        let quests: Vec<(String, Vec<String>)> = raw
            .parts
            .iter()
            .filter_map(|p| match p {
                RawPart::Fragment(f) if f[0] == "quest" && f.len() > 1 => Some((f[1].clone(), f[2..].to_vec())),
                _ => None,
            })
            .collect();
        // a quest's book comes with its main hand-in, not a second offer (Queen of the Sands' Bottled Storm)
        let books: Vec<&Quest> = quests
            .iter()
            .filter(|(id, chosen)| chosen.is_empty() || chosen.contains(id))
            .filter_map(|(id, _)| route.quests.get(id))
            .collect();
        let points = books.iter().map(|q| q.points + u8::from(q.book.as_deref() == Some("skill"))).sum();
        let respec = books.iter().any(|q| q.book.as_deref() == Some("regrets"));
        let optional = |p: &RawPart| matches!(p, RawPart::Fragment(f) if f[0] == "optional");
        lines.push(Line {
            parts: raw.parts.iter().filter(|p| !optional(p)).flat_map(|p| with_npc(route, p)).collect(),
            subs: raw.subs.iter().map(|s| s.iter().map(|p| part(route, p)).collect()).collect(),
            gems: Vec::new(),
            optional: raw.parts.iter().any(optional),
            points,
            respec,
            shop: Vec::new(),
            quests,
        });
        if let Some(to) = enters {
            let to_name = route.areas.get(&to).map(|a| a.name.clone());
            let lines = std::mem::take(&mut lines);
            steps.push(Step { act, lines, to: Some(to), to_name, notes: notes.take(), town_visit: None });
        }
    }
    if !lines.is_empty() {
        steps.push(Step { act, lines, to: None, to_name: None, notes, town_visit: None });
    }
    // counting only the act's own town, as Cyclon does: Act 2's trip to Lioneye's Watch isn't one
    let mut visits = (0, 0); // (act, Town visits in it so far)
    for i in 1..steps.len() {
        let act = steps[i].act;
        let own_town = |to: &str| route.is_town(to) && route.areas.get(to).is_some_and(|a| a.act == act);
        if steps[i - 1].to.as_deref().is_some_and(own_town) {
            visits = (act, if visits.0 == act { visits.1 + 1 } else { 1 });
            steps[i].town_visit = Some(visits.1);
        }
    }
    steps
}

/// Fills in each line's gems to take or buy, as exile-leveling does: walking the route
/// in order, each hand-in gives the first gem of the Build its class may take that it
/// isn't getting already, and its NPCs sell every gem of the Build not taken or bought
/// before. The class's starting gems are never picked as rewards.
pub fn pick_gems(route: &Route, steps: &mut [Step], plan: &GemPlan) {
    let allowed = |classes: &[String]| classes.is_empty() || classes.contains(&plan.class);
    let mut taken: HashSet<&str> = HashSet::new();
    if let Some((start, chest)) = route.characters.get(&plan.class) {
        taken.extend([start.as_str(), chest.as_str()]);
    }
    let mut bought: HashSet<&str> = HashSet::new();
    let pick = |id: &str, buy: bool, npc: &str| {
        let name = route.gems.get(id).map_or_else(|| id.to_string(), |g| g.name.clone());
        let socketed = plan.socketed.contains(&name.to_lowercase());
        GemPick { name, buy, npc: npc.to_string(), socketed }
    };
    for line in steps.iter_mut().flat_map(|s| s.lines.iter_mut()) {
        for (quest_id, chosen) in &line.quests {
            let Some(quest) = route.quests.get(quest_id) else { continue };
            let offers: Vec<&Offer> =
                quest.offers.iter().filter(|(id, _)| chosen.is_empty() || chosen.contains(id)).map(|(_, o)| o).collect();
            for offer in &offers {
                let reward = plan.wanted.iter().find(|id| {
                    !taken.contains(id.as_str()) && offer.take.get(id.as_str()).is_some_and(|c| allowed(c))
                });
                if let Some(id) = reward {
                    taken.insert(id);
                    line.gems.push(pick(id, false, &offer.npc));
                }
            }
            for offer in &offers {
                for id in &plan.wanted {
                    if taken.contains(id.as_str()) || bought.contains(id.as_str()) {
                        continue;
                    }
                    if let Some(buy) = offer.buy.get(id).filter(|b| allowed(&b.classes)) {
                        bought.insert(id);
                        line.gems.push(pick(id, true, &buy.npc));
                    }
                }
            }
        }
        let to_buy: Vec<&str> = line.gems.iter().filter(|g| g.buy && !g.socketed).map(|g| g.name.as_str()).collect();
        if to_buy.len() >= 2 {
            line.shop = shop_searches(route, &to_buy);
        }
    }
}

/// The game's search boxes take at most this many characters.
const SEARCH_MAX: usize = 50;

/// Searches for the shop window that between them find `names`: each gem by a short piece
/// of its name no other gem's name has, joined with | (the search takes regular expressions).
pub fn shop_searches(route: &Route, names: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in names.iter().map(|n| search_token(route, n)) {
        match out.last_mut() {
            Some(last) if last.len() + 1 + token.len() <= SEARCH_MAX => {
                last.push('|');
                last.push_str(&token);
            }
            _ => out.push(token),
        }
    }
    out
}

/// The shortest piece of `name` that's in no other gem's name (Vaal and Awakened gems
/// aren't sold in the campaign, so they don't count), in quotes when it holds a space.
fn search_token(route: &Route, name: &str) -> String {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.locked().get(name) {
        return t.clone();
    }
    let lower = name.to_lowercase();
    let others: Vec<String> = route
        .gems
        .values()
        .map(|g| g.name.to_lowercase())
        .filter(|n| *n != lower && !n.starts_with("vaal ") && !n.starts_with("awakened "))
        .collect();
    let unique = |piece: &str| !others.iter().any(|o| o.contains(piece));
    let n = lower.len();
    let pieces = |spaces: bool| {
        // four letters at least, and longer across a space: short pieces turn up in the
        // gems' description text, which the shop's search reads too
        (4..=n).flat_map(|len| (0..=n - len).map(move |at| (at, len))).find_map(|(at, len)| {
            let piece = lower.get(at..at + len)?;
            let ok = !piece.starts_with(' ') && !piece.ends_with(' ') && (if piece.contains(' ') { spaces && len >= 7 } else { true });
            (ok && unique(piece)).then(|| piece.to_string())
        })
    };
    let token = match pieces(false).or_else(|| pieces(true)) {
        Some(p) if p.contains(' ') => format!("\"{p}\""),
        Some(p) => p,
        None => format!("\"{lower}\""),
    };
    cache.locked().insert(name.to_string(), token.clone());
    token
}

/// A gap between two area changes longer than this was a break (AFK, the game closed),
/// not play: the timer doesn't count it.
pub const BREAK_SECS: u64 = 15 * 60;

/// The campaign's play time for one Character, from the log's area changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunTimer {
    /// seconds played, counted between area changes
    pub played: u64,
    /// the log time of the last area change; None after the game restarted
    pub last: Option<u64>,
    /// the last act entered
    pub act: u8,
    /// `ends[a]`: `played` when act `a` was finished (index 0: the run's start at the
    /// Twilight Strand). None for acts not seen from start to end.
    pub ends: Vec<Option<u64>>,
}

impl RunTimer {
    /// Seconds spent in act `a`, when the timer saw all of it.
    pub fn act_time(&self, a: u8) -> Option<u64> {
        let a = a as usize;
        Some(self.ends.get(a).copied().flatten()? - self.ends.get(a.checked_sub(1)?).copied().flatten()?)
    }
}

/// A Trial of Ascendancy: the area it's in, its act, and the Labyrinth it opens.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Trial {
    pub area: String,
    pub name: String,
    pub act: u8,
    /// 0 the Labyrinth (Acts 1–3), 1 the Cruel Labyrinth (6–7), 2 the Merciless Labyrinth (8–10)
    pub lab: u8,
}

/// Every Trial of Ascendancy on the route, in its order: each "Complete the trial" line, in the
/// area the route last entered.
pub fn trials(route: &Route) -> &'static [Trial] {
    static ALL: OnceLock<Vec<Trial>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Trial> = Vec::new();
        let mut last: Option<&str> = None;
        for l in &route.lines {
            let mut trial = false;
            for p in &l.parts {
                if let RawPart::Fragment(f) = p {
                    match (f.first().map(String::as_str), f.get(1)) {
                        (Some("enter"), Some(id)) => last = Some(id),
                        (Some("trial"), _) => trial = true,
                        _ => {}
                    }
                }
            }
            let Some(area) = last.filter(|a| trial && !route.is_town(a)) else { continue };
            if out.iter().any(|t| t.area == area) {
                continue;
            }
            let lab = match l.act {
                0..=5 => 0,
                6..=7 => 1,
                _ => 2,
            };
            let name = route.areas.get(area).map_or_else(|| area.to_string(), |a| a.name.clone());
            out.push(Trial { area: area.to_string(), name, act: l.act, lab });
        }
        out
    })
}

/// The act an area counts for in the timer: the campaign's acts 1–10, and 11 for the
/// Epilogue's Karui Shores, which ends act 10. Labyrinth trials, hideouts and maps don't count.
pub fn timer_act(route: &Route, area: &str) -> Option<u8> {
    if area.contains("Labyrinth") {
        return None;
    }
    route.areas.get(area).map(|a| a.act).filter(|a| (1..=11).contains(a))
}

/// Moves the timer on for an area change at log time `at`. Returns the acts finished by it.
pub fn tick(timer: &mut Option<RunTimer>, area: &str, act: Option<u8>, at: u64) -> Vec<u8> {
    let Some(act) = act else {
        // still time played (a trial, the hideout), just no act
        if let Some(t) = timer {
            count(t, at);
        }
        return Vec::new();
    };
    let t = timer.get_or_insert_with(|| {
        let mut t = RunTimer { act, ..RunTimer::default() };
        // the run starts at the Twilight Strand; begun anywhere else, the first act seen isn't whole
        if area == "1_1_1" {
            t.ends = vec![Some(0)];
        }
        t
    });
    count(t, at);
    let mut finished = Vec::new();
    while t.act < act {
        let a = t.act as usize;
        if t.ends.len() <= a {
            t.ends.resize(a + 1, None);
        }
        t.ends[a] = Some(t.played);
        finished.push(t.act);
        t.act += 1;
    }
    finished.retain(|a| t.act_time(*a).is_some());
    finished
}

fn count(t: &mut RunTimer, at: u64) {
    if let Some(last) = t.last {
        let gap = at.saturating_sub(last);
        if gap <= BREAK_SECS {
            t.played += gap;
        }
    }
    t.last = Some(at);
}

/// The Character levels that get full experience in an area of `area_level`: those within
/// 3 + level/16 of it. The margin grows with the Character's level, so the band is unbroken.
pub fn full_exp_levels(area_level: u32) -> (u32, u32) {
    let ok = |level: u32| level.abs_diff(area_level) <= 3 + level / 16;
    let lo = (1..=100).find(|&l| ok(l)).unwrap_or(1);
    let hi = (lo..=100).take_while(|&l| ok(l)).last().unwrap_or(lo);
    (lo, hi)
}

impl Route {
    /// Towns and hideouts: places the player goes back to between zones.
    pub fn is_town(&self, area: &str) -> bool {
        self.areas.get(area).is_some_and(|a| a.town) || area.starts_with("Hideout")
    }
}

/// Where the guide goes when the Character enters `area` (a `town` or not) while on step
/// `current`. The current step's target moves it to the next step; a later step's target
/// skips ahead past it, counting the steps between as done. A town, or a zone some earlier
/// step already entered, only counts as the current step's target: the route sends the
/// player back to town to hand in quests and back through zones it has passed, and those
/// trips mustn't skip to the step that enters them again later. Anywhere else leaves it
/// where it is. `steps.len()` means the campaign is done.
pub fn advance(steps: &[Step], current: usize, area: &str, town: bool) -> usize {
    let targets = |s: &Step| s.to.as_deref() == Some(area);
    if steps.get(current).is_some_and(targets) {
        return current + 1;
    }
    if town || steps[..current.min(steps.len())].iter().any(targets) {
        return current;
    }
    steps.iter().enumerate().skip(current).find(|(_, s)| targets(s)).map_or(current, |(i, _)| i + 1)
}

/// The step in `after` matching step `current` of `before`, when the switches change and
/// steps come or go: the same target area (the same occurrence of it, for areas entered
/// twice), or the next step's that still exists.
pub fn same_place(before: &[Step], current: usize, after: &[Step]) -> usize {
    for (i, step) in before.iter().enumerate().skip(current) {
        let Some(to) = step.to.as_deref() else { continue };
        let nth = before[..i].iter().filter(|s| s.to.as_deref() == Some(to)).count();
        if let Some((j, _)) = after.iter().enumerate().filter(|(_, s)| s.to.as_deref() == Some(to)).nth(nth) {
            return j;
        }
    }
    // the last lines (no target) or the campaign done. A saved step past the end (the route
    // got shorter in an update) is the campaign done, not an underflow.
    after.len().saturating_sub(before.len().saturating_sub(current))
}

#[cfg(test)]
mod tests {
    #[test]
    fn shop_searches_find_each_gem_and_no_other() {
        let r = route();
        let names: Vec<String> = r.gems.values().map(|g| g.name.to_lowercase()).collect();
        let want = ["Added Cold Damage Support", "Frostblink", "Faster Attacks Support", "Holy Flame Totem", "Fireball"];
        let searches = shop_searches(r, &want);
        assert!(searches.iter().all(|s| s.len() <= SEARCH_MAX), "{searches:?}");
        let tokens: Vec<String> = searches.iter().flat_map(|s| s.split('|')).map(|t| t.trim_matches('"').to_string()).collect();
        assert_eq!(tokens.len(), want.len());
        for (token, gem) in tokens.iter().zip(want) {
            assert!(gem.to_lowercase().contains(token.as_str()), "{token} in {gem}");
            let hits = names.iter().filter(|n| n.contains(token.as_str()) && !n.starts_with("vaal ") && !n.starts_with("awakened ")).count();
            assert_eq!(hits, 1, "{token} finds only {gem}");
        }
    }

    #[test]
    fn times_the_acts_without_breaks() {
        let r = route();
        let mut t = None;
        let mut go = |area: &str, at: u64| tick(&mut t, area, timer_act(r, area), at);
        assert!(go("1_1_1", 1000).is_empty());
        assert!(go("1_1_2", 1060).is_empty());
        // a night away: not counted
        assert!(go("1_1_3", 1060 + 8 * 3600).is_empty());
        let night = 1060 + 8 * 3600;
        assert!(go("1_Labyrinth_boss_3", night + 30).is_empty(), "a trial is no act");
        assert_eq!(go("1_2_town", night + 100), vec![1]);
        drop(go);
        let timer = t.clone().unwrap();
        assert_eq!(timer.played, 60 + 100);
        assert_eq!(timer.act_time(1), Some(160));
        assert_eq!(timer.act, 2);

        // begun in Act 3: Act 3 isn't whole, Act 4 is
        let mut t = None;
        tick(&mut t, "1_3_1", timer_act(r, "1_3_1"), 0);
        assert!(tick(&mut t, "1_4_1", timer_act(r, "1_4_1"), 600).is_empty());
        assert_eq!(tick(&mut t, "1_5_1", timer_act(r, "1_5_1"), 900), vec![4]);
        assert_eq!(t.unwrap().act_time(4), Some(300));
    }

    use super::*;

    /// a small route of our own: two zones and a town
    fn tiny(lines: &str) -> Route {
        let areas = r#"{"z1":{"name":"The Coast","level":2,"town":false},"z2":{"name":"The Mud Flats","level":3,"town":false},"t":{"name":"Lioneye's Watch","level":1,"town":true}}"#;
        let json = format!(
            r#"{{"source":"s","lines":{lines},"areas":{areas},"quests":{{}},"characters":{{}},"gems":{{}},"remap":{{}},"vaal":{{}},"awakened":{{}}}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn an_optional_line_is_marked_and_loses_the_mark() {
        let route = tiny(
            r#"[{"act":1,"when":null,"parts":[["optional"],"Open the ",["generic","Strongbox"]],"subs":[]},
                {"act":1,"when":null,"parts":["Reach ",["level","4"]," ➞ ",["enter","z1"]],"subs":[]}]"#,
        );
        let steps = steps(&route, &Options::default());
        let [a, b] = &steps[0].lines[..] else { panic!() };
        assert!(a.optional && !b.optional);
        assert_eq!(a.parts[0], Part { kind: "text".into(), text: "Open the ".into() });
        assert_eq!(b.parts[1], Part { kind: "level".into(), text: "4".into() });
    }

    #[test]
    fn notes_belong_to_their_step_only() {
        let route = tiny(
            r#"[{"act":1,"when":null,"parts":["➞ ",["enter","z1"]],"subs":[],"notes":"https://x/Coast"},
                {"act":1,"when":["BANDIT_OAK",true],"parts":["Skip"],"subs":[],"notes":"https://x/Mud"},
                {"act":1,"when":null,"parts":["➞ ",["enter","z2"]],"subs":[]},
                {"act":1,"when":null,"parts":["➞ ",["enter","t"]],"subs":[]}]"#,
        );
        let notes: Vec<_> = steps(&route, &Options::default()).into_iter().map(|s| s.notes).collect();
        assert_eq!(notes, [Some("https://x/Coast".into()), Some("https://x/Mud".into()), None]);
    }


    #[test]
    fn every_step_ends_in_a_known_area() {
        let r = route();
        let steps = steps(r, &Options::default());
        assert!(steps.len() > 100, "the whole campaign: {}", steps.len());
        assert_eq!(steps[0].to.as_deref(), Some("1_1_town"));
        assert_eq!(steps[0].to_name.as_deref(), Some("Lioneye's Watch"));
        assert_eq!(steps[0].act, 1);
        for s in &steps[..steps.len() - 1] {
            let to = s.to.as_deref().unwrap();
            assert!(r.areas.contains_key(to), "{to}");
        }
        assert_eq!(steps.last().unwrap().act, 10);
        assert!(r.source.contains("exile-leveling"));
    }

    #[test]
    fn a_step_shows_names_not_ids() {
        let steps = steps(route(), &Options::default());
        let first = &steps[0].lines;
        assert_eq!(first[0].parts, vec![
            Part { kind: "text".into(), text: "Find and kill ".into() },
            Part { kind: "kill".into(), text: "Hillock".into() },
        ]);
        assert_eq!(first.last().unwrap().parts[1], Part { kind: "enter".into(), text: "Lioneye's Watch".into() });
        let quest = &steps[1].lines[0].parts[1];
        assert_eq!((quest.kind.as_str(), quest.text.as_str()), ("quest", "Enemy at the Gate"));
    }

    #[test]
    fn every_act_follows_cyclon() {
        let r = route();
        for act in 1..=10 {
            assert!(r.cyclon.contains_key(&act.to_string()), "act {act}");
        }
        assert!(r.lines.iter().all(|l| l.when.as_ref().is_none_or(|(s, _)| s.starts_with("BANDIT_"))));
    }

    #[test]
    fn act_1_follows_cyclon() {
        let r = route();
        assert!(r.cyclon.contains_key("1"));
        let act1: Vec<Step> = steps(r, &Options::default()).into_iter().filter(|s| s.act == 1).collect();
        let to: Vec<_> = act1.iter().filter_map(|s| s.to.as_deref()).collect();
        // Mud Flats and the Submerged Passage's waypoint before the Tidal Island
        let at = |id: &str| to.iter().position(|t| *t == id).unwrap();
        assert!(at("1_1_4_1") < at("1_1_2a"));
        // every Town visit is a step of its own: seven trips to Lioneye's Watch
        assert_eq!(to.iter().filter(|t| **t == "1_1_town").count(), 7);
        // every step in a zone links to Cyclon's page for it; Town visits link nowhere
        for (i, s) in act1.iter().enumerate() {
            let in_town = i > 0 && act1[i - 1].to.as_deref() == Some("1_1_town");
            let cyclon = s.notes.as_deref().is_some_and(|n| n.starts_with("https://www.definitivguide.com/docs/PoE1/Act%201/"));
            assert!(cyclon != in_town, "step {i} to {:?}: {:?}", s.to, s.notes);
        }
        let visits: Vec<_> = act1.iter().filter_map(|s| s.town_visit).collect();
        assert_eq!(visits, [1, 2, 3, 4, 5, 6, 7]);
        let lines = || act1.iter().flat_map(|s| &s.lines);
        assert_eq!(lines().filter(|l| l.optional).count(), 1);
        let targets: Vec<_> = lines().flat_map(|l| &l.parts).filter(|p| p.kind == "level").map(|p| p.text.as_str()).collect();
        assert_eq!(targets, ["4", "11.5"]);
    }

    #[test]
    fn the_bandit_choice_picks_one_act_2_route() {
        let r = route();
        let text = |o: Options| -> String {
            steps(r, &o).iter().filter(|s| s.act == 2).flat_map(|s| &s.lines).flat_map(|l| &l.parts).map(|p| p.text.clone()).collect()
        };
        let kill = text(Options::default());
        let oak = text(Options { bandit: Bandit::Oak });
        assert_ne!(kill, oak);
        assert!(kill.contains("Oak") && kill.contains("Kraityn") && kill.contains("Alira"));
    }

    #[test]
    fn hand_ins_name_their_passive_and_respec_points() {
        let all = steps(route(), &Options::default());
        let lines: Vec<&Line> = all.iter().flat_map(|s| &s.lines).collect();
        let line = |text: &str| *lines.iter().find(|l| l.parts.iter().any(|p| p.text == text)).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(line("The Cloven One").points, 1);
        let npc = |l: &Line| l.parts.iter().find(|p| p.kind == "npc").map(|p| p.text.clone());
        assert_eq!(npc(line("The Cloven One")).as_deref(), Some("Bestel"));
        assert_eq!(npc(line("Corpus Malachus")), None);
        assert!(line("Fallen from Grace").respec && line("Fallen from Grace").points == 0);
        // one per Book of Skill (22) and 2 for killing all bandits: the game's 24
        assert_eq!(lines.iter().map(|l| l.points as u32).sum::<u32>(), 24);
        let helped = steps(route(), &Options { bandit: Bandit::Oak });
        assert_eq!(helped.iter().flat_map(|s| &s.lines).map(|l| l.points as u32).sum::<u32>(), 22);
    }

    fn plan(class: &str, names: &[&str]) -> GemPlan {
        let r = route();
        GemPlan {
            class: class.into(),
            wanted: names.iter().map(|n| r.reward_id("", n).unwrap_or_else(|| panic!("{n}"))).collect(),
            socketed: HashSet::new(),
        }
    }

    fn picks(class: &str, names: &[&str]) -> Vec<(u8, String, bool, String)> {
        let r = route();
        let mut s = steps(r, &Options::default());
        pick_gems(r, &mut s, &plan(class, names));
        s.iter().flat_map(|s| s.lines.iter().flat_map(move |l| l.gems.iter().map(move |g| (s.act, g.name.clone(), g.buy, g.npc.clone())))).collect()
    }

    #[test]
    fn the_first_hand_in_gives_the_builds_gem() {
        let got = picks("Witch", &["Freezing Pulse", "Frostblink"]);
        assert_eq!(got[0], (1, "Freezing Pulse".into(), false, "Tarkleigh".into()));
        // each gem once: taken or bought, never both
        let names: Vec<_> = got.iter().map(|g| g.1.as_str()).collect();
        assert_eq!(names.iter().filter(|n| **n == "Freezing Pulse").count(), 1);
        assert_eq!(names.iter().filter(|n| **n == "Frostblink").count(), 1);
    }

    #[test]
    fn a_gem_the_class_cant_take_is_bought() {
        // Marauders can't take Freezing Pulse from Enemy at the Gate
        let got = picks("Marauder", &["Freezing Pulse"]);
        assert_eq!(got.len(), 1);
        assert!(got[0].2, "bought: {got:?}");
    }

    #[test]
    fn the_starting_gem_is_never_picked_as_a_reward() {
        let got = picks("Witch", &["Fireball"]);
        assert!(got.iter().all(|g| g.2), "Fireball only bought, if at all: {got:?}");
    }

    #[test]
    fn socketed_gems_are_marked() {
        let r = route();
        let mut s = steps(r, &Options::default());
        let mut p = plan("Witch", &["Freezing Pulse"]);
        p.socketed.insert("freezing pulse".into());
        pick_gems(r, &mut s, &p);
        assert!(s.iter().flat_map(|s| &s.lines).flat_map(|l| &l.gems).all(|g| g.socketed));
    }

    #[test]
    fn pob_ids_are_put_right() {
        let r = route();
        assert_eq!(r.reward_id("Metadata/Items/Gems/SkillGemVaalFireball", "Vaal Fireball").as_deref(), Some("Metadata/Items/Gems/SkillGemFireball"));
        assert_eq!(r.reward_id("Metadata/Items/Gems/Smite", "Smite").as_deref(), Some("Metadata/Items/Gems/SkillGemSmite"));
        assert_eq!(r.reward_id("", "Added Fire Damage").as_deref(), Some("Metadata/Items/Gems/SupportGemAddedFireDamage"));
    }

    #[test]
    fn full_experience_levels_widen_with_level() {
        assert_eq!(full_exp_levels(1), (1, 4));
        assert_eq!(full_exp_levels(10), (7, 13));
        assert_eq!(full_exp_levels(32), (28, 37));
        assert_eq!(full_exp_levels(68), (62, 75));
    }

    fn mini() -> Vec<Step> {
        ["a", "b", "town", "c", "b", "d"]
            .iter()
            .map(|to| Step { act: 1, lines: Vec::new(), to: Some(to.to_string()), to_name: None, notes: None, town_visit: None })
            .collect()
    }

    #[test]
    fn entering_the_target_moves_to_the_next_step() {
        assert_eq!(advance(&mini(), 0, "a", false), 1);
        assert_eq!(advance(&mini(), 1, "b", false), 2);
        assert_eq!(advance(&mini(), 2, "town", true), 3);
    }

    #[test]
    fn a_later_area_skips_ahead_and_nothing_moves_back() {
        // skipping c's step: entering d jumps past it
        assert_eq!(advance(&mini(), 1, "d", false), 6);
        // back in an earlier zone: stays put
        assert_eq!(advance(&mini(), 3, "a", false), 3);
        // b is entered twice: going back to it before c stays put, the second time counts on its own step
        assert_eq!(advance(&mini(), 3, "b", false), 3);
        assert_eq!(advance(&mini(), 4, "b", false), 5);
        // a trip to town never skips to the step that enters it later
        assert_eq!(advance(&mini(), 1, "town", true), 1);
        // an area the route never enters (the hideout)
        assert_eq!(advance(&mini(), 2, "HideoutFelled", true), 2);
        // the campaign done
        assert_eq!(advance(&mini(), 6, "d", false), 6);
    }

    #[test]
    fn a_logout_in_act_10_stays_on_its_step() {
        // logging out to Oriath Docks to sell, on a step heading somewhere else
        let r = route();
        let s = steps(r, &Options::default());
        let blocks = s.iter().position(|s| s.to.as_deref() == Some("2_10_7")).unwrap();
        assert_eq!(advance(&s, blocks, "2_10_town", r.is_town("2_10_town")), blocks);
        assert!(r.is_town("HideoutFelled") && !r.is_town("2_10_1"));
    }

    #[test]
    fn changing_the_switches_keeps_the_place() {
        let r = route();
        let kill = steps(r, &Options::default());
        let oak = steps(r, &Options { bandit: Bandit::Oak });
        // on the step heading to the Fellshrine Ruins, after the bandits, either way
        let ruins = |s: &[Step]| s.iter().position(|s| s.to.as_deref() == Some("1_2_15")).unwrap();
        assert_eq!(same_place(&kill, ruins(&kill), &oak), ruins(&oak));
        assert_eq!(same_place(&oak, ruins(&oak), &kill), ruins(&kill));
        // done stays done
        assert_eq!(same_place(&kill, kill.len(), &oak), oak.len());
        // a step saved past the end, as after an update that shortened the route
        assert_eq!(same_place(&kill, kill.len() + 5, &oak), oak.len());
    }

    #[test]
    fn a_new_character_catches_up_on_its_first_campaign_area() {
        // no progress yet: the first area entered lands right after its first step
        assert_eq!(advance(&mini(), 0, "c", false), 4);
    }
}

#[cfg(test)]
mod build_tests {
    use super::*;

    #[test]
    fn the_test_build_gets_its_gems() {
        let r = route();
        let b = crate::pob::decode(include_str!("../tests/pohx-rf.txt")).unwrap();
        let mut wanted = Vec::new();
        for g in b.skill_sets.iter().flat_map(|s| &s.groups).filter(|g| g.enabled && !g.granted).flat_map(|g| &g.gems).filter(|g| g.enabled) {
            if let Some(id) = r.reward_id(&g.id, &g.name) {
                if !wanted.contains(&id) {
                    wanted.push(id);
                }
            }
        }
        let mut s = steps(r, &Options::default());
        pick_gems(r, &mut s, &GemPlan { class: "Marauder".into(), wanted, socketed: HashSet::new() });
        let got: Vec<String> = s.iter().flat_map(|s| s.lines.iter().flat_map(move |l| l.gems.iter().map(move |g| format!("A{} {} {} ({})", s.act, if g.buy { "$" } else { "★" }, g.name, g.npc)))).collect();
        assert!(got[0].starts_with("A1 ★"), "{got:?}");
        assert!(got.iter().any(|g| g.contains("Righteous Fire")), "{got:?}");
    }
}

#[cfg(test)]
mod walk_tests {
    use super::*;

    #[test]
    fn walking_the_route_with_town_trips_moves_one_step_at_a_time() {
        let r = route();
        for options in [Options::default(), Options { bandit: Bandit::Alira }, Options { bandit: Bandit::Kraityn }] {
            let s = steps(r, &options);
            let towns: Vec<&str> = r.areas.iter().filter(|(_, a)| a.town).map(|(id, _)| id.as_str()).collect();
            let mut at = 0;
            while at < s.len() - 1 {
                // a trip to any town, and back into a zone already passed, changes nothing
                for t in towns.iter().filter(|t| s[at].to.as_deref() != Some(**t)) {
                    assert_eq!(advance(&s, at, t, true), at, "town {t} on step {at}");
                }
                if at > 0 {
                    let back = s[at - 1].to.as_deref().unwrap();
                    if s[at].to.as_deref() != Some(back) {
                        assert_eq!(advance(&s, at, back, r.is_town(back)), at, "back to {back} on step {at}");
                    }
                }
                let to = s[at].to.as_deref().unwrap();
                assert_eq!(advance(&s, at, to, r.is_town(to)), at + 1, "step {at}");
                at += 1;
            }
        }
    }
}
