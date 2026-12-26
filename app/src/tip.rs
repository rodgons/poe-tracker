// The shared game-style tooltip: a header band tinted by what it is, centred lines below
// separators. Drawn by us, no GGG frame art. It follows the mouse; a layer of its own, so moving
// the mouse redraws only the tooltip.
use crate::text::{plain, t, tf};
use crate::theme::*;
use gpui::{anchored, deferred, div, point, prelude::*, px, Context, Div, FontWeight, Hsla, IntoElement, SharedString, Window};
use poe_tracker_core::items::{ModRow, Rarity, Row};

#[derive(Clone, PartialEq)]
pub enum Tip {
    /// a passive: its name and stats, red for a Refund
    Passive { name: String, refund: bool, stats: Vec<String> },
    /// a gem in a socket
    Gem { name: String, have: Option<String>, support: bool, state: Option<String>, want: Option<String>, mine: Option<String>, slot: Option<String> },
    Item(Box<RowTip>),
    /// a plain hint, as a page's title attribute gave
    Hint(String),
}

#[derive(Clone, PartialEq)]
pub struct RowTip {
    pub title: String,
    pub subtitle: String,
    pub rarity: &'static str,
    pub slot: String,
    pub copies: usize,
    pub implicits: Vec<(String, Hsla)>,
    pub mods: Vec<(String, Hsla)>,
    pub influences: Vec<String>,
}

fn mod_color(m: &ModRow) -> Hsla {
    use poe_tracker_core::items::Kind;
    if m.searched == Some(false) {
        return c(DIM);
    }
    match m.kind {
        Some(Kind::Crafted) | Some(Kind::Enchant) => c(ICRAFT),
        Some(Kind::Fractured) => c(IFRAC),
        _ => c(IMOD),
    }
}

pub fn rarity_name(r: Rarity) -> &'static str {
    match r {
        Rarity::Normal => "normal",
        Rarity::Magic => "magic",
        Rarity::Rare => "rare",
        Rarity::Unique => "unique",
    }
}

impl RowTip {
    pub fn of(r: &Row) -> RowTip {
        RowTip {
            title: r.title.clone(),
            subtitle: r.subtitle.clone(),
            rarity: rarity_name(r.rarity),
            slot: r.slot.clone(),
            copies: r.copies,
            implicits: r.implicits.iter().map(|m| (m.text.clone(), mod_color(m))).collect(),
            mods: r.mods.iter().map(|m| (m.text.clone(), mod_color(m))).collect(),
            influences: r.influences.clone(),
        }
    }
}

pub struct TipLayer {
    pub tip: Option<(u64, Tip)>,
}

impl TipLayer {
    pub fn new() -> Self {
        TipLayer { tip: None }
    }
}

/// Header colours: background top, bottom, text.
fn band(kind: &str) -> (u32, u32, u32) {
    match kind {
        "refund" => (0x3a1612, 0x1d0b09, REFUND),
        "gem" => (0x11302c, 0x081816, 0x1ba29b),
        "normal" => (0x2a2a2a, 0x151515, INORMAL),
        "magic" => (0x1d1d3a, 0x0f0f1d, NEXT),
        "rare" => (0x36321a, 0x1b190d, IRARE),
        "unique" => (0x3a230f, 0x1d1309, IUNIQUE),
        _ => (0x2e2615, 0x17130a, ALLOC),
    }
}

fn sep(d: Div) -> Div {
    d.mt(px(6.)).pt(px(6.)).border_t_1().border_color(c(PANEL_RULE))
}

pub fn render_tip(tip: &Tip) -> Div {
    let frame = div()
        .min_w(px(200.))
        .max_w(px(340.))
        .bg(rgba_of(0x080705, 0.97))
        .border_1()
        .border_color(c(0x6e5a3a))
        .shadow_lg()
        .text_size(px(13.5))
        .line_height(px(19.))
        .font_family(BODY)
        .flex()
        .flex_col()
        .items_center()
        .text_center();
    let head = |kind: &str, title: SharedString| {
        let (a, b, color) = band(kind);
        div()
            .w_full()
            .px(px(14.))
            .pt(px(7.))
            .pb(px(6.))
            .border_b_1()
            .border_color(c(0x6e5a3a))
            .bg(gradient(a, b))
            .text_color(c(color))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(15.))
            .line_height(px(19.))
            .text_center()
            .child(title)
    };
    let body = || div().w_full().px(px(14.)).pt(px(7.)).pb(px(9.)).flex().flex_col().items_center();
    match tip {
        Tip::Hint(s) => div()
            .max_w(px(320.))
            .px(px(10.))
            .py(px(6.))
            .bg(c(CARD))
            .border_1()
            .border_color(c(PANEL_EDGE))
            .rounded(px(4.))
            .shadow_lg()
            .text_size(px(13.))
            .text_color(c(INK))
            .font_family(BODY)
            .child(plain(s)),
        Tip::Passive { name, refund, stats } => {
            let f = frame.child(head(if *refund { "refund" } else { "passive" }, name.split(" → ").next().unwrap_or("").to_string().into()));
            if stats.is_empty() {
                f
            } else {
                f.child(body().children(stats.iter().map(|s| div().text_color(c(IMOD)).child(s.clone()))))
            }
        }
        Tip::Gem { name, have, support, state, want, mine, slot } => {
            let kind = if state.as_deref() == Some("remove") {
                t("gems.removeHint")
            } else {
                t(if *support { "gems.support" } else { "gems.skill" })
            };
            let mut b = body().child(div().text_color(c(DIM)).text_size(px(12.5)).child(match have {
                Some(h) => format!("{kind} · {h}"),
                None => kind,
            }));
            if let Some(want) = want {
                let mut s = format!("{} {want}", t("section.build"));
                if let Some(m) = mine {
                    s.push_str(&format!(" · {} {m}", t("gems.yours")));
                }
                b = b.child(sep(div()).w_full().child(s));
            } else if let Some(m) = mine {
                b = b.child(sep(div()).w_full().child(format!("{} · {m}", slot.clone().unwrap_or_default())));
            }
            if let Some(st) = state {
                b = b.child(sep(div()).w_full().flex().justify_center().child(crate::sections::mark(st)));
            }
            frame.child(head("gem", name.clone().into())).child(b)
        }
        Tip::Item(r) => {
            let two = r.rarity == "rare" || r.rarity == "unique";
            let title = if two && r.subtitle != "Rare" { format!("{}\n{}", r.title, r.subtitle) } else { r.title.clone() };
            let mut b = body().child(div().text_color(c(DIM)).text_size(px(12.5)).child(if r.copies > 1 {
                format!("{} · ×{}", r.slot, r.copies)
            } else {
                r.slot.clone()
            }));
            let lines = |v: &Vec<(String, Hsla)>| v.iter().map(|(s, col)| div().text_color(*col).child(s.clone())).collect::<Vec<_>>();
            if !r.implicits.is_empty() {
                b = b.child(sep(div()).w_full().flex().flex_col().items_center().children(lines(&r.implicits)));
            }
            b = b.child(if r.mods.is_empty() {
                sep(div()).w_full().text_color(c(DIM)).child(t("items.byName"))
            } else {
                sep(div()).w_full().flex().flex_col().items_center().children(lines(&r.mods))
            });
            if !r.influences.is_empty() {
                let s = r.influences.iter().map(|x| tf("items.influence", &[("name", x)])).collect::<Vec<_>>().join(" · ");
                b = b.child(sep(div()).w_full().text_color(c(DIM)).child(s));
            }
            frame.child(head(r.rarity, title.into())).child(b)
        }
    }
}

impl Render for TipLayer {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Some((_, tip)) = &self.tip else { return div().into_any_element() };
        let m = window.mouse_position();
        deferred(anchored().position(point(m.x + px(14.), m.y + px(14.))).snap_to_window_with_margin(px(8.)).child(render_tip(tip))).with_priority(5).into_any_element()
    }
}
