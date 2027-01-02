// Tree specs named for the levels they're for ("Lvl 01-30", "Level 60", "lvl 90 Going Block"):
// which one a Character's level calls for, so the app can offer it, or switch to it, on a level-up.
use crate::pob::Build;
use serde::Serialize;

/// A later Tree spec the Character's level has reached: Switch or Not now.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SpecOffer {
    pub spec: usize,
    pub title: String,
    /// the level that reached it
    pub level: u32,
}

/// The levels a spec's title names: its first level, and its last when it gives a range.
/// None when the title names no level ("Endgame", "CHECK POB NOTES").
pub fn title_level(title: &str) -> Option<(u32, Option<u32>)> {
    let lower = title.to_lowercase();
    let mut search = lower.as_str();
    while !search.is_empty() {
        // "lvl", "lv", "level", "lvl." or "level:" (the longest first), then the level
        let at = ["level", "lvl", "lv"].iter().filter_map(|w| search.find(w).map(|i| (i, w.len()))).min_by_key(|(i, len)| (*i, std::cmp::Reverse(*len)))?;
        // a word of its own: not the middle of "travel 3"
        let starts_word = search[..at.0].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let rest = search[at.0 + at.1..].trim_start_matches(['.', ':', ' ']);
        if let (true, Some((lo, rest))) = (starts_word, number(rest)) {
            let rest = rest.trim_start();
            let hi = ["-", "–", "to "].iter().find_map(|sep| rest.strip_prefix(sep)).and_then(|r| number(r.trim_start())).map(|(n, _)| n);
            return (1..=100).contains(&lo).then_some((lo, hi.filter(|h| *h >= lo && *h <= 100)));
        }
        search = &search[at.0 + at.1..];
    }
    None
}

fn number(s: &str) -> Option<(u32, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    Some((s[..end].parse().ok()?, &s[end..]))
}

/// The spec the Build has for `level`: of the specs whose titles name a level, the one starting
/// latest at or below it. None when no title names a level at or below it.
pub fn spec_for_level(build: &Build, level: u32) -> Option<usize> {
    build
        .specs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((i, title_level(&s.title)?.0)))
        .filter(|(_, lo)| *lo <= level)
        // the last of equal starts: PoB lists a Build's specs in order
        .max_by_key(|(i, lo)| (*lo, *i))
        .map(|(i, _)| i)
}

/// The next spec after `spec` by level: the one starting soonest above its first level.
pub fn next_spec(build: &Build, spec: usize) -> Option<(usize, u32)> {
    let (from, _) = title_level(&build.specs.get(spec)?.title)?;
    build
        .specs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((i, title_level(&s.title)?.0)))
        .filter(|(_, lo)| *lo > from)
        .min_by_key(|(i, lo)| (*lo, *i))
}

/// A later spec the Character's level has reached while it follows an earlier one. Only from a
/// spec that names its levels: one that doesn't was picked for another reason.
pub fn reached(build: &Build, spec: usize, level: u32) -> Option<usize> {
    let (from, _) = title_level(&build.specs.get(spec)?.title)?;
    let to = spec_for_level(build, level)?;
    (to != spec && title_level(&build.specs[to].title)?.0 > from).then_some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_levels_in_spec_titles() {
        assert_eq!(title_level("Lvl 01-30 (1)"), Some((1, Some(30))));
        assert_eq!(title_level("Lvl 31-40 (2) RF Start"), Some((31, Some(40))));
        assert_eq!(title_level("Lvl 90 Going Block"), Some((90, None)));
        assert_eq!(title_level("Level 60"), Some((60, None)));
        assert_eq!(title_level("level: 12 to 24"), Some((12, Some(24))));
        assert_eq!(title_level("lv.70 – 85 mapping"), Some((70, Some(85))));
        assert_eq!(title_level("Leveling (lvl 20)"), Some((20, None)));
        assert_eq!(title_level("CHECK POB NOTES FOR INFORMATION"), None);
        assert_eq!(title_level("Endgame"), None);
        assert_eq!(title_level("Leveling"), None);
        assert_eq!(title_level("Level 400"), None);
    }

    fn build(titles: &[&str]) -> Build {
        let mut b = crate::pob::decode(include_str!("../tests/pohx-rf.txt")).unwrap();
        let spec = b.specs[0].clone();
        b.specs = titles.iter().map(|t| crate::pob::Spec { title: t.to_string(), ..spec.clone() }).collect();
        b
    }

    #[test]
    fn finds_the_spec_a_level_calls_for() {
        let b = build(&["Notes", "Lvl 01-30", "Lvl 31-40", "Lvl 41-60", "Lvl 81-90", "Lvl 90 Block"]);
        assert_eq!(spec_for_level(&b, 12), Some(1));
        assert_eq!(spec_for_level(&b, 31), Some(2));
        assert_eq!(spec_for_level(&b, 70), Some(3));
        assert_eq!(spec_for_level(&b, 90), Some(5));
        assert_eq!(next_spec(&b, 1), Some((2, 31)));
        assert_eq!(next_spec(&b, 5), None);
        assert_eq!(next_spec(&b, 0), None);
        // reached: only forward, and only from a spec that names its levels
        assert_eq!(reached(&b, 1, 31), Some(2));
        assert_eq!(reached(&b, 1, 30), None);
        assert_eq!(reached(&b, 3, 35), None);
        assert_eq!(reached(&b, 0, 50), None);
    }
}
