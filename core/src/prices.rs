// Prices for the Items and Gems sections from poe.ninja: uniques by name and base, gems by level
// and quality. Fetched only when the player presses Check prices, and kept in memory for the
// league. Rares aren't priced: their worth is in their mods, and the Trade links cover them.
// docs/adr/0003-poe-ninja-prices.md
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;

const SITE: &str = "https://poe.ninja/poe1/api/economy";
const USER_AGENT: &str = concat!("poe-tracker/", env!("CARGO_PKG_VERSION"), " (github.com/rodgons/poe-tracker)");
/// poe.ninja's categories that hold what a Build wears and sockets
const KINDS: [&str; 6] = ["UniqueArmour", "UniqueWeapon", "UniqueAccessory", "UniqueFlask", "UniqueJewel", "SkillGem"];
/// fewer listings than this and the price is a guess
pub const FEW: u32 = 10;

/// One thing's price, as the sections show it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Price {
    pub chaos: f64,
    pub listings: u32,
    /// which of poe.ninja's lines it is when that matters: "6L", "20/20", a unique's variant
    pub what: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Unique {
    base: String,
    links: Option<u32>,
    variant: Option<String>,
    chaos: f64,
    listings: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct GemLine {
    level: u32,
    quality: u32,
    variant: String,
    chaos: f64,
    listings: u32,
}

/// One league's prices.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub league: String,
    /// seconds since 1970 when they were fetched
    pub at: u64,
    /// chaos per divine, when poe.ninja gave the rate
    pub divine: Option<f64>,
    /// by lowercase name
    uniques: HashMap<String, Vec<Unique>>,
    /// by lowercase name, " support" kept
    gems: HashMap<String, Vec<GemLine>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    name: String,
    #[serde(default)]
    base_type: Option<String>,
    #[serde(default)]
    links: Option<u32>,
    #[serde(default)]
    variant: Option<String>,
    chaos_value: f64,
    #[serde(default)]
    listing_count: Option<u32>,
    #[serde(default)]
    gem_level: Option<u32>,
    #[serde(default)]
    gem_quality: Option<u32>,
    #[serde(default)]
    corrupted: Option<bool>,
}

#[derive(Deserialize)]
struct Overview {
    lines: Vec<Line>,
}

impl Table {
    /// Adds one category's answer.
    fn add(&mut self, kind: &str, body: Overview) {
        for l in body.lines {
            let listings = l.listing_count.unwrap_or(0);
            let name = l.name.to_lowercase();
            if kind == "SkillGem" {
                // a corrupted gem can't be levelled or have quality added: not what a build buys
                if l.corrupted == Some(true) {
                    continue;
                }
                let line = GemLine {
                    level: l.gem_level.unwrap_or(1),
                    quality: l.gem_quality.unwrap_or(0),
                    variant: l.variant.unwrap_or_default(),
                    chaos: l.chaos_value,
                    listings,
                };
                self.gems.entry(name).or_default().push(line);
            } else {
                let line = Unique {
                    base: l.base_type.unwrap_or_default().to_lowercase(),
                    links: l.links,
                    variant: l.variant,
                    chaos: l.chaos_value,
                    listings,
                };
                self.uniques.entry(name).or_default().push(line);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.uniques.is_empty() && self.gems.is_empty()
    }

    /// A unique by its name and, when known, its base. Of its lines: the fewest links (a 6-link
    /// only when that's all poe.ninja lists, as for Tabula Rasa), then the one most listed.
    pub fn unique(&self, name: &str, base: Option<&str>) -> Option<Price> {
        let all = self.uniques.get(&name.trim().to_lowercase())?;
        let base = base.map(|b| b.trim().to_lowercase());
        let on_base: Vec<&Unique> = all.iter().filter(|u| base.as_ref().is_some_and(|b| *b == u.base)).collect();
        let lines: Vec<&Unique> = if on_base.is_empty() { all.iter().collect() } else { on_base };
        let fewest = lines.iter().map(|u| u.links.unwrap_or(0)).min()?;
        let best = lines.into_iter().filter(|u| u.links.unwrap_or(0) == fewest).max_by_key(|u| u.listings)?;
        let what = [best.links.map(|l| format!("{l}L")), best.variant.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        Some(Price { chaos: best.chaos, listings: best.listings, what })
    }

    /// A gem at the level and quality the Build wants, uncorrupted: the highest level poe.ninja
    /// lists at or under the wanted one (a level 12 gem is bought at level 1 and levelled), with
    /// 20 quality when the Build wants 20 or more, else without.
    pub fn gem(&self, name: &str, support: bool, level: u32, quality: u32) -> Option<Price> {
        let mut key = name.trim().to_lowercase();
        if support && !key.ends_with(" support") {
            key.push_str(" support");
        }
        let lines = self.gems.get(&key)?;
        let at = lines.iter().map(|g| g.level).filter(|l| *l <= level.max(1)).max().or_else(|| lines.iter().map(|g| g.level).min())?;
        let at_level = lines.iter().filter(|g| g.level == at);
        let wanted = |g: &&GemLine| if quality >= 20 { g.quality >= 20 } else { g.quality == 0 };
        let best = at_level
            .clone()
            .filter(wanted)
            .max_by_key(|g| g.listings)
            .or_else(|| at_level.min_by(|a, b| a.chaos.total_cmp(&b.chaos)))?;
        Some(Price { chaos: best.chaos, listings: best.listings, what: best.variant.clone() })
    }
}

/// A league's table from poe.ninja answers already in hand: for benches/hot_paths.rs.
#[cfg(feature = "bench")]
pub fn table_from(league: &str, answers: &[(&str, &[u8])]) -> Result<Table, String> {
    let mut table = Table { league: league.to_string(), ..Default::default() };
    for (kind, body) in answers {
        table.add(kind, serde_json::from_slice(body).map_err(|e| e.to_string())?);
    }
    Ok(table)
}

/// poe.ninja's league parameter: everything but letters and digits escaped.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Gets one JSON answer, read as a stream: a category is a few megabytes.
fn get<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, String> {
    let failed = |e: &dyn std::fmt::Display| crate::i18n::tr("msg.pricesFailed", &[("error", e)]);
    let resp = ureq::get(url).set("User-Agent", USER_AGENT).timeout(crate::poeapi::TIMEOUT).call().map_err(|e| failed(&e))?;
    let mut body = Vec::new();
    resp.into_reader().take(64 << 20).read_to_end(&mut body).map_err(|e| failed(&e))?;
    serde_json::from_slice(&body).map_err(|e| failed(&e))
}

/// The league's prices from poe.ninja: one request per category, plus the divine rate.
pub fn fetch(league: &str, now: u64) -> Result<Table, String> {
    let mut table = Table { league: league.to_string(), at: now, ..Default::default() };
    for kind in KINDS {
        let body: Overview = get(&format!("{SITE}/stash/current/item/overview?league={}&type={kind}", encode(league)))?;
        table.add(kind, body);
    }
    if table.is_empty() {
        return Err(crate::i18n::tr("msg.pricesNone", &[("league", &league)]));
    }
    table.divine = get::<serde_json::Value>(&format!("{SITE}/exchange/current/overview?league={}&type=Currency", encode(league)))
        .ok()
        .and_then(|v| divine_rate(&v));
    Ok(table)
}

/// Chaos per divine from the currency answer, whose `rates` are divines per chaos.
fn divine_rate(v: &serde_json::Value) -> Option<f64> {
    let core = v.get("core")?;
    if core.get("primary")?.as_str()? != "chaos" {
        return None;
    }
    let per_chaos = core.get("rates")?.get("divine")?.as_f64()?;
    (per_chaos > 0.0).then_some(1.0 / per_chaos)
}

/// Solo Self-Found leagues have no trade, so no prices.
pub fn tradeable(league: &str) -> bool {
    !(league.contains("SSF") || league.contains("Solo Self-Found"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let mut t = Table::default();
        let uniques = r#"{"lines":[
            {"name":"Tabula Rasa","baseType":"Simple Robe","links":6,"chaosValue":4.0,"listingCount":1096},
            {"name":"Quill Rain","baseType":"Short Bow","chaosValue":1.0,"listingCount":300},
            {"name":"Quill Rain","baseType":"Short Bow","links":5,"chaosValue":20.0,"listingCount":40},
            {"name":"Quill Rain","baseType":"Short Bow","links":6,"chaosValue":90.0,"listingCount":4},
            {"name":"Foulborn Quill Rain","baseType":"Short Bow","variant":"Area","chaosValue":3.0,"listingCount":252},
            {"name":"Foulborn Quill Rain","baseType":"Short Bow","variant":"Mana Bow","chaosValue":7.0,"listingCount":320},
            {"name":"Atziri's Splendour","baseType":"Sacrificial Garb","variant":"Armour/ES","chaosValue":5.0,"listingCount":30},
            {"name":"Atziri's Splendour","baseType":"Sacrificial Garb","variant":"Evasion/ES","chaosValue":8.0,"listingCount":12},
            {"name":"Ventor's Gamble","baseType":"Gold Ring","chaosValue":2.0}
        ]}"#;
        t.add("UniqueArmour", serde_json::from_str(uniques).unwrap());
        let gems = r#"{"lines":[
            {"name":"Arc","variant":"1","gemLevel":1,"chaosValue":1.0,"listingCount":267},
            {"name":"Arc","variant":"1/20","gemLevel":1,"gemQuality":20,"chaosValue":1.6,"listingCount":343},
            {"name":"Arc","variant":"20","gemLevel":20,"chaosValue":3.0,"listingCount":22},
            {"name":"Arc","variant":"20/20","gemLevel":20,"gemQuality":20,"chaosValue":8.0,"listingCount":33},
            {"name":"Arc","variant":"21/20c","gemLevel":21,"gemQuality":20,"corrupted":true,"chaosValue":14.8,"listingCount":86},
            {"name":"Added Fire Damage Support","variant":"20/20","gemLevel":20,"gemQuality":20,"chaosValue":5.0,"listingCount":48},
            {"name":"Awakened Multistrike Support","variant":"4","gemLevel":4,"chaosValue":50.0,"listingCount":12},
            {"name":"Awakened Multistrike Support","variant":"5/20","gemLevel":5,"gemQuality":20,"chaosValue":900.0,"listingCount":3}
        ]}"#;
        t.add("SkillGem", serde_json::from_str(gems).unwrap());
        t
    }

    #[test]
    fn unique_takes_its_fewest_links_then_the_most_listed() {
        let t = table();
        let p = t.unique("Quill Rain", Some("Short Bow")).unwrap();
        assert_eq!((p.chaos, p.what.as_str()), (1.0, ""));
        // only ever 6-linked
        let p = t.unique("Tabula Rasa", Some("Simple Robe")).unwrap();
        assert_eq!((p.chaos, p.what.as_str()), (4.0, "6L"));
        assert_eq!(t.unique("Foulborn Quill Rain", Some("Short Bow")).unwrap().what, "Mana Bow");
        assert_eq!(t.unique("atziri's splendour", None).unwrap().chaos, 5.0);
    }

    #[test]
    fn unique_on_another_base_still_prices_by_name() {
        let t = table();
        assert_eq!(t.unique("Ventor's Gamble", Some("Iron Ring")).unwrap().chaos, 2.0);
        assert_eq!(t.unique("Ventor's Gamble", Some("Gold Ring")).unwrap().listings, 0);
        assert!(t.unique("Headhunter", None).is_none());
    }

    #[test]
    fn gem_at_the_wanted_level_and_quality() {
        let t = table();
        assert_eq!(t.gem("Arc", false, 20, 20).unwrap().what, "20/20");
        assert_eq!(t.gem("Arc", false, 20, 0).unwrap().what, "20");
        // levelling: bought at level 1
        assert_eq!(t.gem("Arc", false, 12, 0).unwrap().what, "1");
        assert_eq!(t.gem("Arc", false, 12, 20).unwrap().what, "1/20");
        // corrupted lines never count
        assert_eq!(t.gem("Arc", false, 21, 20).unwrap().what, "20/20");
        // PoB drops " Support"
        assert_eq!(t.gem("Added Fire Damage", true, 20, 20).unwrap().chaos, 5.0);
        // 20 quality wanted but only levels without it listed at level 4: the cheapest there
        assert_eq!(t.gem("Awakened Multistrike", true, 4, 20).unwrap().what, "4");
        assert_eq!(t.gem("Awakened Multistrike", true, 5, 20).unwrap().chaos, 900.0);
        assert!(t.gem("Arc", true, 20, 20).is_none());
    }

    #[test]
    fn divine_rate_from_the_currency_answer() {
        let v: serde_json::Value = serde_json::from_str(r#"{"core":{"primary":"chaos","rates":{"divine":0.004}}}"#).unwrap();
        assert_eq!(divine_rate(&v), Some(250.0));
        let v: serde_json::Value = serde_json::from_str(r#"{"core":{"primary":"divine","rates":{"chaos":250}}}"#).unwrap();
        assert_eq!(divine_rate(&v), None);
    }

    #[test]
    fn league_names_escape_and_ssf_has_no_prices() {
        assert_eq!(encode("Hardcore Covens"), "Hardcore%20Covens");
        assert!(tradeable("Covens"));
        assert!(!tradeable("SSF Covens"));
        assert!(!tradeable("Solo Self-Found"));
    }
}

/// Prices the sample build's uniques and gems against poe.ninja itself:
/// `cargo test --lib live_prices -- --ignored --nocapture LEAGUE=…`
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "calls poe.ninja"]
    fn live_prices() {
        let league = std::env::var("LEAGUE").unwrap_or_else(|_| "Standard".into());
        let t = super::fetch(&league, 0).unwrap();
        println!("divine = {:?}c", t.divine);
        let b = crate::pob::decode(include_str!("../tests/pohx-rf.txt")).unwrap();
        let mut priced = 0;
        for i in &b.items {
            let Some(p) = crate::items::parse(&i.text).filter(|p| p.rarity == crate::items::Rarity::Unique) else { continue };
            let price = t.unique(&p.name, p.base.as_deref());
            priced += price.is_some() as usize;
            println!("{:<28} {:?}", p.name, price.map(|p| (p.chaos, p.listings, p.what)));
        }
        assert!(priced > 0);
        for g in b.skill_sets.iter().flat_map(|s| &s.groups).flat_map(|g| &g.gems).take(25) {
            println!("{:<28} {}/{} {:?}", g.name, g.level, g.quality, t.gem(&g.name, g.support, g.level, g.quality).map(|p| (p.chaos, p.what)));
        }
    }
}
