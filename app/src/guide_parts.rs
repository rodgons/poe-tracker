// Draws Leveling guide lines for the Guide panel and the Main window's Guide section. Each
// fragment kind has an icon or a type style as well as a colour, never colour alone. A line flows
// as words, so it wraps like text.
use crate::icons::{icon, Icon};
use crate::text::{clock, t, tf};
use crate::theme::*;
use gpui::{div, prelude::*, px, svg, AnyElement, Div, FontWeight, Hsla, Radians, Transformation};
use poe_tracker_core::app::{GuideView, TimerView};
use poe_tracker_core::guide::{GemPick, Line, Part, Step};

#[derive(Clone)]
pub enum Piece {
    Text { s: String, color: Option<Hsla>, weight: Option<FontWeight>, italic: bool, size: Option<f32> },
    Icon(Icon, Hsla),
    Arrow(f32),
}

fn txt(s: &str, color: Option<Hsla>, weight: Option<FontWeight>, italic: bool) -> Piece {
    Piece::Text { s: s.to_string(), color, weight, italic, size: None }
}

fn kind_icon(kind: &str) -> Option<Icon> {
    Some(match kind {
        "kill" => Icon::Kill,
        "quest" => Icon::Quest,
        "waypoint" | "waypoint_get" => Icon::Waypoint,
        "logout" => Icon::Logout,
        "portal" => Icon::Portal,
        "trial" | "ascend" => Icon::Trial,
        "crafting" => Icon::Crafting,
        _ => return None,
    })
}

fn style(kind: &str) -> (Option<Hsla>, Option<FontWeight>, bool) {
    match kind {
        "kill" => (Some(c(KILL)), Some(FontWeight::SEMIBOLD), false),
        "enter" => (Some(c(ALLOC)), Some(FontWeight::SEMIBOLD), false),
        "quest" => (Some(c(NEXT)), Some(FontWeight::SEMIBOLD), false),
        "waypoint" | "waypoint_get" | "logout" | "portal" | "trial" | "ascend" | "crafting" | "area" | "npc" => (None, Some(FontWeight::SEMIBOLD), false),
        "quest_text" | "generic" | "arena" => (Some(c(ITEM)), None, true),
        _ => (None, None, false),
    }
}

/// A line's parts as words: (pieces, space before).
fn words(parts: &[Part], level: Option<u32>, done: bool) -> Vec<Vec<Piece>> {
    let mut out: Vec<Vec<Piece>> = Vec::new();
    let mut cur: Vec<Piece> = Vec::new();
    let push_text = |out: &mut Vec<Vec<Piece>>, cur: &mut Vec<Piece>, s: &str, color: Option<Hsla>, weight: Option<FontWeight>, italic: bool| {
        let mut first = true;
        for chunk in s.split(' ') {
            if !first
                && !cur.is_empty() {
                    out.push(std::mem::take(cur));
                }
            first = false;
            if !chunk.is_empty() {
                cur.push(txt(chunk, color, weight, italic));
            }
        }
    };
    for p in parts {
        match p.kind.as_str() {
            "text" => push_text(&mut out, &mut cur, &p.text, None, None, false),
            "level" => {
                let label = tf("guide.levelTarget", &[("level", &p.text)]);
                let want: f32 = p.text.parse().unwrap_or(0.);
                let (lo, hi) = (want.floor() as u32, want.ceil() as u32);
                let (color, mark) = match level {
                    None => (None, None),
                    Some(l) if l < lo => (Some(c(REFUND)), Some("▼")),
                    Some(l) if l > hi => (Some(c(OK)), Some("▲")),
                    Some(_) => (Some(c(OK)), Some("●")),
                };
                if let Some(m) = mark {
                    cur.push(txt(&format!("{m} "), color, Some(FontWeight::SEMIBOLD), false));
                }
                // a Level target stays one word
                cur.push(txt(&label, color, Some(FontWeight::SEMIBOLD), false));
            }
            // a compass direction in degrees, as exile-leveling writes it: 0 is up (north), 90 right
            "dir" => cur.push(Piece::Arrow(p.text.parse().unwrap_or(0.))),
            kind => {
                let (mut color, weight, italic) = style(kind);
                if done && matches!(kind, "kill" | "enter" | "quest") {
                    color = None;
                }
                if let Some(i) = kind_icon(kind) {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.push(Piece::Icon(i, color.unwrap_or(c(INK))));
                    if kind == "waypoint_get" {
                        cur.push(txt("+", None, Some(FontWeight::BOLD), false));
                    }
                    cur.push(txt("\u{2009}", None, None, false));
                }
                push_text(&mut out, &mut cur, &p.text, color, weight, italic);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn arrow_svg() -> &'static [u8] {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M2 6.6h7.2V3.2L14.5 8l-5.3 4.8V9.4H2z" fill="#000"/></svg>"##
}

fn piece(p: &Piece, base: Hsla, size: f32) -> AnyElement {
    match p {
        Piece::Text { s, color, weight, italic, size: sz } => {
            let mut d = div().text_color(color.unwrap_or(base)).child(s.clone());
            if let Some(w) = weight {
                d = d.font_weight(*w);
            }
            if *italic {
                d = d.italic();
            }
            if let Some(z) = sz {
                d = d.text_size(px(*z));
            }
            d.into_any_element()
        }
        Piece::Icon(i, color) => div().mr(px(2.)).child(icon(*i, size * 0.95, *color)).into_any_element(),
        Piece::Arrow(deg) => {
            let r = Radians((deg - 90.).to_radians());
            svg().data(arrow_svg()).size(px(size)).text_color(c(ALLOC)).with_transformation(Transformation::rotate(r)).into_any_element()
        }
    }
}

/// Words flowing like text, wrapping between words.
pub fn flow(words: Vec<Vec<Piece>>, base: Hsla, size: f32) -> Div {
    div().flex().flex_wrap().items_center().gap_x(px(size * 0.27)).children(words.into_iter().map(|w| div().flex().items_center().children(w.iter().map(|p| piece(p, base, size)))))
}

pub fn line(parts: &[Part], level: Option<u32>, done: bool, base: Hsla, size: f32) -> Div {
    flow(words(parts, level, done), base, size)
}

/// What a quest hand-in on the line gives the Character: passive points, respec points.
pub fn reward(l: &Line) -> Vec<Vec<Piece>> {
    let mut out = Vec::new();
    if l.points > 0 {
        out.push(vec![Piece::Text { s: format!("+ {}", tf("guide.points", &[("count", &l.points)])), color: Some(c(OK)), weight: Some(FontWeight::SEMIBOLD), italic: false, size: Some(12.3) }]);
    }
    if l.respec {
        out.push(vec![Piece::Text { s: format!("↺ {}", t("guide.respec")), color: Some(c(PLAN)), weight: Some(FontWeight::SEMIBOLD), italic: false, size: Some(12.3) }]);
    }
    out
}

/// The tag before an Optional line, which the pages also dim.
pub fn optional_tag() -> Div {
    div()
        .px(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(c(PLAN))
        .text_color(c(PLAN))
        .text_size(px(11.5))
        .line_height(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t("guide.optional").to_uppercase())
}

/// The heading of a step spent in town.
pub fn town(s: &Step) -> Option<Div> {
    let n = s.town_visit?;
    Some(div().mb(px(1.)).text_size(px(11.7)).font_weight(FontWeight::BOLD).text_color(c(ALLOC)).child(tf("guide.townVisit", &[("n", &n)]).to_uppercase()))
}

/// The Build's gem at a quest hand-in: ★ take as the reward, $ buy from the NPC. The name copies
/// for the game's search (`copy` makes that piece); ✓ when the Character already has it socketed.
pub fn gem(g: &GemPick, name: AnyElement) -> Div {
    let key = if g.buy { "guide.buy" } else { "guide.take" };
    // "Take {gem}" / "Buy {gem}": the words around the gem's place
    let template = tf(key, &[("gem", &"\u{1}")]);
    let (before, after) = template.split_once('\u{1}').unwrap_or((&template, ""));
    let color = if g.buy { c(INK) } else { c(ALLOC) };
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x(px(4.))
        .text_color(color)
        .when(g.socketed, |d| d.opacity(0.6))
        .child(div().w(px(14.)).text_center().font_weight(FontWeight::BOLD).text_color(if g.buy { c(NEXT) } else { c(ALLOC) }).child(if g.buy { "$" } else { "★" }))
        .when(!before.trim().is_empty(), |d| d.child(before.trim().to_string()))
        .child(name)
        .when(!after.trim().is_empty(), |d| d.child(after.trim().to_string()))
        .child(div().text_color(c(PLAN)).text_size(px(12.5)).child(g.npc.clone()))
        .when(g.socketed, |d| d.child(div().text_color(c(OK)).font_weight(FontWeight::BOLD).child("✓")))
}

// ---- the run's numbers: play time, passive points, resistances ----

/// Counting on from the last area change while the game runs, up to what counts as a break.
pub fn played_now(tm: &TimerView) -> u64 {
    let extra = tm.since.map_or(0, |s| poe_tracker_core::app::now_secs().saturating_sub(s).min(tm.break_secs));
    tm.played + extra
}

/// One act's time against the fastest it ever took.
pub fn act_time(v: &GuideView, act: u8) -> Option<Div> {
    let (_, took, best) = v.timer.as_ref()?.acts.iter().find(|(n, ..)| *n == act)?;
    let mut d = div().flex().items_center().gap(px(4.)).ml(px(8.)).font_family(BODY).text_size(px(13.6)).font_weight(FontWeight::SEMIBOLD).text_color(c(PLAN)).child(icon(Icon::Clock, 13., c(PLAN))).child(clock(*took));
    match best {
        Some(b) if took <= b => d = d.child(div().text_color(c(OK)).child(t("guide.timer.best"))),
        Some(b) => d = d.child(format!("· {}", tf("guide.timer.bestWas", &[("time", &clock(*b))]))),
        None => {}
    }
    Some(d)
}

/// "−1:20" ahead, "+0:45" behind.
pub fn signed(secs: i64) -> String {
    format!("{}{}", if secs < 0 { "−" } else { "+" }, clock(secs.unsigned_abs()))
}

/// The act the Guide is in; the last once the campaign's done. (The Guide panel's view holds
/// the current step only.)
fn current_act(v: &GuideView) -> u8 {
    let step = if v.steps.len() == 1 { v.steps.first() } else { v.steps.get(v.step).or(v.steps.last()) };
    step.map_or(10, |s| s.act)
}

/// The Labyrinth the act's trials open: 0 (Acts 1–5), 1 Cruel (6–7), 2 Merciless (8–10).
fn lab_of(act: u8) -> u8 {
    match act {
        0..=5 => 0,
        6..=7 => 1,
        _ => 2,
    }
}

/// How the run stands against the comparison: behind it live in this act, else the last
/// finished act's lead or loss. With its explanation.
fn split(tm: &TimerView) -> Option<(i64, String)> {
    if !tm.whole {
        return None;
    }
    let vs = if tm.vs_best_run { "guide.split.vsBest" } else { "guide.split.vsActs" };
    let now = played_now(tm);
    if let Some(goal) = tm.goal.filter(|g| now > *g) {
        return Some((now as i64 - goal as i64, tf("guide.split.live", &[("vs", &t(vs))])));
    }
    let (act, d) = tm.splits.last()?;
    Some((*d, tf("guide.split.title", &[("act", act), ("vs", &t(vs))])))
}

/// One act's deaths and its lead or loss, for its heading.
pub fn act_extras(v: &GuideView, act: u8) -> Vec<Div> {
    let mut out = Vec::new();
    let small = || div().flex().items_center().gap(px(3.)).ml(px(10.)).font_family(BODY).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD);
    if let Some(d) = v.timer.as_ref().and_then(|tm| tm.splits.iter().find(|(a, _)| *a == act)).map(|(_, d)| *d) {
        out.push(small().text_color(c(if d <= 0 { OK } else { REFUND })).child(signed(d)));
    }
    if let Some(n) = v.deaths.get(act as usize).copied().filter(|n| *n > 0) {
        out.push(small().text_color(c(DIM)).child(icon(Icon::Skull, 13., c(DIM))).child(n.to_string()));
    }
    out
}

/// What may go wrong soon: passive points not spent, resistances Kitava leaves negative.
pub fn warnings(v: &GuideView) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(p) = &v.points {
        let want = p.levels + p.quests;
        if (p.tree as u32) < want {
            out.push(tf("guide.warn.points", &[("count", &(want - p.tree as u32))]));
        }
    }
    if let Some(r) = &v.resists {
        let names = ["fire", "cold", "lightning"];
        let low: Vec<String> = (0..3).filter(|i| r.gear[*i] - r.penalty < 0).map(|i| tf(&format!("guide.res.{}", names[i]), &[("value", &(r.gear[i] - r.penalty))])).collect();
        if !low.is_empty() {
            let key = if r.upcoming { "guide.warn.resAfter" } else { "guide.warn.res" };
            out.push(tf(key, &[("list", &low.join(", "))]));
        }
    }
    out
}

/// The warnings as one line, for the Guide panel.
pub fn warning_line(v: &GuideView) -> Option<Div> {
    let w = warnings(v);
    (!w.is_empty()).then(|| {
        div()
            .flex()
            .items_start()
            .gap(px(6.))
            .px(px(8.))
            .py(px(3.))
            .rounded(px(5.))
            .text_size(px(12.5))
            .line_height(px(17.))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(ca(REFUND_BG))
            .border_1()
            .border_color(ca(0xe8574b8c))
            .child(icon(Icon::Warn, 12., c(REFUND)).mt(px(2.)))
            .child(div().flex_1().child(w.join(" · ")))
    })
}

/// Ticks or unticks something by its id (a trial's area, an After the campaign item).
pub type Toggle = std::rc::Rc<dyn Fn(&str, bool, &mut gpui::App)>;

/// A box to tick, with its label.
fn tick(id: (&'static str, usize), done: bool, label: impl IntoElement, size: f32, toggle: &Toggle, key: String) -> gpui::Stateful<Div> {
    let toggle = toggle.clone();
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.))
        .cursor_pointer()
        .text_size(px(size))
        .text_color(if done { c(DIM) } else { c(INK) })
        .hover(|s| s.text_color(c(ALLOC)))
        .child(
            div()
                .size(px(size - 1.))
                .flex_none()
                .rounded(px(3.))
                .border_1()
                .border_color(if done { c(ALLOC) } else { c(LINE) })
                .bg(if done { c(ALLOC) } else { c(SCENE) })
                .flex()
                .items_center()
                .justify_center()
                .when(done, |d| d.child(icon(Icon::Check, size - 4., c(SCENE)))),
        )
        .child(label)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| toggle(&key, !done, cx))
}

/// The act's Trials of Ascendancy, each ticked when its area was entered (a click changes it).
pub fn act_trials(v: &GuideView, act: u8, toggle: &Toggle) -> Option<Div> {
    let mine: Vec<_> = v.trials.iter().enumerate().filter(|(_, tr)| tr.trial.act == act).collect();
    (!mine.is_empty()).then(|| {
        let mut d = div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(2.)).font_family(BODY).font_weight(FontWeight::MEDIUM).child(icon(Icon::Trial, 13., c(PLAN)));
        for (i, tr) in mine {
            d = d.child(tick(("trial", i), tr.done, tr.trial.name.clone(), 13., toggle, tr.trial.area.clone()));
        }
        d
    })
}

/// After the campaign: what's left once Act 10 is behind, each ticked by the app or by hand.
pub fn after_list(v: &GuideView, size: f32, toggle: &Toggle) -> Div {
    let mut d = div().flex().flex_col().gap(px(4.));
    for (i, a) in v.after.iter().enumerate() {
        let label = div().flex().flex_wrap().gap_x(px(6.)).child(t(&format!("after.{}", a.id))).when(a.auto, |d| d.child(div().text_color(c(OK)).text_size(px(size - 2.)).child(t("after.auto"))));
        d = d.child(tick(("after", i), a.done, label, size, toggle, a.id.to_string()));
    }
    d
}

/// The stats line: timer, points against what the level and quests give, resistances.
pub fn stats(v: &GuideView) -> Vec<(Div, String)> {
    let mut out = Vec::new();
    if let Some(tm) = &v.timer {
        let title = tf("guide.timer.title", &[("minutes", &(tm.break_secs / 60))]);
        out.push((div().flex().items_center().gap(px(4.)).child(icon(Icon::Clock, 13., c(INK))).child(clock(played_now(tm))), title));
        if let Some((d, title)) = split(tm) {
            out.push((div().text_color(c(if d <= 0 { OK } else { REFUND })).child(signed(d)), title));
        }
    }
    let deaths: u32 = v.deaths.iter().sum();
    if deaths > 0 {
        let here = v.deaths.get(current_act(v) as usize).copied().unwrap_or(0);
        out.push((div().flex().items_center().gap(px(4.)).child(icon(Icon::Skull, 13., c(INK))).child(deaths.to_string()), tf("guide.deaths.title", &[("count", &deaths), ("act", &here)])));
    }
    let lab = lab_of(current_act(v));
    let trials: Vec<_> = v.trials.iter().filter(|tr| tr.trial.lab == lab).collect();
    if !trials.is_empty() {
        let done = trials.iter().filter(|tr| tr.done).count();
        let left: Vec<&str> = trials.iter().filter(|tr| !tr.done).map(|tr| tr.trial.name.as_str()).collect();
        let title = if left.is_empty() { t(&format!("guide.trials.ready.{lab}")) } else { tf(&format!("guide.trials.left.{lab}"), &[("list", &left.join(", "))]) };
        let color = if done == trials.len() { c(OK) } else { c(INK) };
        out.push((div().flex().items_center().gap(px(4.)).text_color(color).child(icon(Icon::Trial, 13., color)).child(tf("guide.trials", &[("done", &done), ("total", &trials.len())])), title));
    }
    if let Some(p) = &v.points {
        let want = p.levels + p.quests;
        let tree = p.tree as u32;
        let (color, mark) = if tree < want {
            (Some(c(REFUND)), "▼ ")
        } else if tree == want {
            (Some(c(OK)), "● ")
        } else {
            (None, "")
        };
        let title = tf("guide.pts.title", &[("levels", &p.levels), ("quests", &p.quests), ("want", &want), ("tree", &p.tree)]);
        let mut d = div().child(format!("{mark}{}", tf("guide.pts", &[("tree", &p.tree), ("want", &want)])));
        if let Some(c) = color {
            d = d.text_color(c);
        }
        out.push((d, title));
    }
    if let Some(r) = &v.resists {
        let names = ["fire", "cold", "lightning", "chaos"];
        let key = if r.upcoming { "guide.res.after" } else { "guide.res.now" };
        let mut d = div().flex().flex_wrap().gap_x(px(6.)).child(tf(key, &[("penalty", &r.penalty)]));
        for (i, g) in r.gear.iter().enumerate() {
            let x = g - r.penalty;
            let low = i < 3 && x < 75;
            d = d.child(div().whitespace_nowrap().when(low, |d| d.text_color(c(REFUND))).child(format!("{}{}", if low { "▼" } else { "" }, tf(&format!("guide.res.{}", names[i]), &[("value", &x)]))));
        }
        out.push((d, tf(&format!("{key}.title"), &[("penalty", &r.penalty)])));
    }
    out
}

/// The Character levels that get full experience in this area, and where the Character's level sits.
pub fn exp(v: &GuideView) -> Option<(Div, String)> {
    let al = v.area_level?;
    let (lo, hi) = v.exp_levels?;
    let title = tf("guide.exp.title", &[("area", &al), ("lo", &lo), ("hi", &hi)]);
    let d = div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap();
    let d = match v.level {
        None => d.opacity(0.8).child(tf("guide.exp.ok", &[("lo", &lo), ("hi", &hi)])),
        Some(l) if l < lo => d.text_color(c(REFUND)).child(format!("▼ {}", tf("guide.exp.under", &[("count", &(lo - l)), ("lo", &lo)]))),
        Some(l) if l > hi => d.text_color(c(REFUND)).child(format!("▲ {}", tf("guide.exp.over", &[("count", &(l - hi)), ("hi", &hi)]))),
        Some(_) => d.text_color(c(OK)).child(format!("● {}", tf("guide.exp.ok", &[("lo", &lo), ("hi", &hi)]))),
    };
    Some((d, title))
}

// ---- the gems that change at the next Tree spec's level ----

/// "At level 31 · Lvl 31-40: + Cyclone, Fortify · − Cleave", for the Gem panel and the Gems section.
/// `most`: the names to show in each list before "and N more" (the Gem panel is narrow).
pub fn gem_swap(sw: &poe_tracker_core::app::GemSwap, size: f32, most: Option<usize>) -> Div {
    let list = |ic: Icon, color: u32, names: &[String]| {
        let n = most.unwrap_or(names.len()).min(names.len());
        let mut text = names[..n].join(", ");
        if n < names.len() {
            text = tf("gems.swapMore", &[("list", &text), ("count", &(names.len() - n))]);
        }
        div().flex().items_start().gap(px(5.)).child(icon(ic, size - 1., c(color)).mt(px(2.))).child(div().flex_1().min_w_0().text_color(c(INK)).child(text))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(9.))
        .py(px(6.))
        .rounded(px(6.))
        .text_size(px(size))
        .bg(ca(ALLOC_BG))
        .border_1()
        .border_color(rgba_of(ALLOC, 0.45))
        .child(div().font_weight(FontWeight::BOLD).text_color(c(ALLOC)).child(tf("gems.swap", &[("level", &sw.level), ("spec", &sw.spec)])))
        .when(!sw.add.is_empty(), |d| d.child(list(Icon::Plus, NEXT, &sw.add)))
        .when(!sw.remove.is_empty(), |d| d.child(list(Icon::Minus, REFUND, &sw.remove)))
}
