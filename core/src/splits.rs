// Act splits: the Personal best (the fastest whole run's act ends), how the run now stands
// against it, and a LiveSplit splits file of it.
use crate::guide::RunTimer;

/// The last act a whole run ends with.
pub const LAST_ACT: u8 = 10;

/// Seconds from the run's start to the end of act `a`, when the timer saw both.
fn split(ends: &[Option<u64>], a: u8) -> Option<u64> {
    Some(ends.get(a as usize).copied().flatten()? - ends.first().copied().flatten()?)
}

/// Keeps the run as the Personal best when it's whole and faster. Says whether it is.
pub fn update_best(best_run: &mut Vec<Option<u64>>, timer: &RunTimer) -> bool {
    let Some(total) = split(&timer.ends, LAST_ACT) else { return false };
    if split(best_run, LAST_ACT).is_some_and(|best| best <= total) {
        return false;
    }
    *best_run = timer.ends.iter().take(LAST_ACT as usize + 1).copied().collect();
    true
}

/// What the run is measured against, as seconds from the start to each act's end
/// (`[a]` for act `a`, index 0 unused): the Personal best, else the best time of each act added
/// up (until an act without one). The flag says which: true for the Personal best.
pub fn comparison(best_run: &[Option<u64>], best_acts: &[Option<u64>]) -> (Vec<Option<u64>>, bool) {
    if split(best_run, LAST_ACT).is_some() {
        return ((0..=LAST_ACT).map(|a| if a == 0 { None } else { split(best_run, a) }).collect(), true);
    }
    let mut sum = Some(0u64);
    let cum = (0..=LAST_ACT)
        .map(|a| {
            if a == 0 {
                return None;
            }
            sum = sum.zip(best_acts.get(a as usize).copied().flatten()).map(|(s, b)| s + b);
            sum
        })
        .collect();
    (cum, false)
}

/// Each finished act's lead (negative) or loss (positive) against `cmp`, in seconds.
pub fn deltas(timer: &RunTimer, cmp: &[Option<u64>]) -> Vec<(u8, i64)> {
    (1..=LAST_ACT).filter_map(|a| Some((a, split(&timer.ends, a)? as i64 - cmp.get(a as usize).copied().flatten()? as i64))).collect()
}

fn clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}.0000000", secs / 3600, secs / 60 % 60, secs % 60)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A LiveSplit splits file (.lss): one segment per act, each with the Personal best's split and
/// the act's best time. `act` names a segment ("Act 3").
pub fn lss(best_run: &[Option<u64>], best_acts: &[Option<u64>], category: &str, act: impl Fn(u8) -> String) -> String {
    let mut segments = String::new();
    for a in 1..=LAST_ACT {
        let pb = split(best_run, a).map_or(String::new(), |s| format!("\n          <RealTime>{}</RealTime>\n        ", clock(s)));
        let best = best_acts.get(a as usize).copied().flatten().map_or(String::new(), |s| format!("\n        <RealTime>{}</RealTime>\n      ", clock(s)));
        segments.push_str(&format!(
            "    <Segment>\n      <Name>{}</Name>\n      <Icon />\n      <SplitTimes>\n        <SplitTime name=\"Personal Best\">{pb}</SplitTime>\n      </SplitTimes>\n      <BestSegmentTime>{best}</BestSegmentTime>\n      <SegmentHistory />\n    </Segment>\n",
            xml(&act(a))
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Run version=\"1.7.0\">\n  <GameIcon />\n  <GameName>Path of Exile</GameName>\n  <CategoryName>{}</CategoryName>\n  <Metadata>\n    <Run id=\"\" />\n    <Platform usesEmulator=\"False\">\n    </Platform>\n    <Region>\n    </Region>\n    <Variables />\n  </Metadata>\n  <Offset>00:00:00</Offset>\n  <AttemptCount>0</AttemptCount>\n  <AttemptHistory />\n  <Segments>\n{segments}  </Segments>\n  <AutoSplitterSettings />\n</Run>\n",
        xml(category)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ends: &[u64]) -> RunTimer {
        RunTimer { ends: ends.iter().map(|e| Some(*e)).collect(), ..RunTimer::default() }
    }

    #[test]
    fn a_faster_whole_run_becomes_the_personal_best() {
        let mut best = Vec::new();
        // not whole: no best
        assert!(!update_best(&mut best, &run(&[0, 600, 1300])));
        let first = run(&[0, 600, 1300, 2000, 2600, 3500, 4000, 4800, 5500, 6100, 7000]);
        assert!(update_best(&mut best, &first));
        assert_eq!(split(&best, 10), Some(7000));
        let slower = run(&[0, 500, 1200, 1900, 2500, 3400, 3900, 4700, 5400, 6000, 7200]);
        assert!(!update_best(&mut best, &slower));
        let faster = run(&[0, 700, 1400, 2100, 2700, 3600, 4100, 4900, 5600, 6200, 6900]);
        assert!(update_best(&mut best, &faster));
        assert_eq!(split(&best, 1), Some(700));
    }

    #[test]
    fn the_run_measures_against_the_best_then_the_best_acts() {
        let best_acts = vec![None, Some(500), Some(600), None, Some(400)];
        let (cmp, pb) = comparison(&[], &best_acts);
        assert!(!pb);
        assert_eq!(&cmp[..5], &[None, Some(500), Some(1100), None, None]);
        let now = run(&[0, 450, 1200]);
        assert_eq!(deltas(&now, &cmp), vec![(1, -50), (2, 100)]);
        // a run not timed from the Twilight Strand has no splits
        let mut late = now.clone();
        late.ends[0] = None;
        assert!(deltas(&late, &cmp).is_empty());
        let best: Vec<Option<u64>> = (0..=10).map(|a| Some(a * 700)).collect();
        let (cmp, pb) = comparison(&best, &best_acts);
        assert!(pb);
        assert_eq!(cmp[3], Some(2100));
    }

    #[test]
    fn writes_a_livesplit_file() {
        let best: Vec<Option<u64>> = (0..=10).map(|a| Some(a * 700)).collect();
        let text = lss(&best, &[None, Some(650)], "Acts 1–10 <any%>", |a| format!("Act {a}"));
        assert!(text.contains("<CategoryName>Acts 1–10 &lt;any%&gt;</CategoryName>"));
        assert_eq!(text.matches("<Segment>").count(), 10);
        assert!(text.contains("<Name>Act 1</Name>"));
        assert!(text.contains("<RealTime>00:11:40.0000000</RealTime>"));
        assert!(text.contains("<RealTime>00:10:50.0000000</RealTime>"));
        assert!(text.contains("<RealTime>01:56:40.0000000</RealTime>"));
    }
}
