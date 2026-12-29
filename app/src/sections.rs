// The Tree, Gems and Items sections, and what they share: the Tree spec chips and the prices.
use crate::icons::{icon, Icon};
use crate::images;
use crate::main_window::{asc_name, bar, empty, empty_with_build_button, Main};
use crate::minitree::{self, Opts, Tree, Xf};
use crate::text::{ago, money, rich, t, tf};
use crate::theme::*;
use crate::tip::{RowTip, Tip};
use crate::widgets::{button, small_button};
use gpui::{
    canvas, div, img, prelude::*, px, AnyElement, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, ScrollEvent, Stateful, Window,
};
use poe_tracker_core::app::{self as core, PricesView};
use poe_tracker_core::gems::Status;
use poe_tracker_core::items::{Rarity, Row};
use poe_tracker_core::prices::Price;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

// ---- the build banner's portrait ----

const PORTRAIT_ZOOM: f32 = 1.6;
const PORTRAIT_FOCUS: (f32, f32) = (0.45, 0.38);

fn portrait_focus(asc: &str) -> (f32, f32) {
    match asc {
        "Slayer" => (0.45, 0.55),
        "Gladiator" => (0.4, 0.58),
        "Champion" => (0.45, 0.55),
        "Deadeye" => (0.56, 0.38),
        "Pathfinder" => (0.62, 0.4),
        "Trickster" => (0.56, 0.42),
        _ => PORTRAIT_FOCUS,
    }
}

/// The Ascendancy's round plate from the tree's sprite sheet, else the class's start art, else
/// its initial: loaded from GGG's image server, never bundled (PRODUCT.md). A plate is zoomed in
/// on its character's head and shoulders.
pub fn portrait(asc: Option<&str>, cls: Option<&str>, size: f32) -> impl IntoElement {
    let art = crate::treeart::art();
    let initial = asc.or(cls).unwrap_or("P").chars().next().unwrap_or('P').to_string();
    let mut rect = None;
    if let Some(a) = asc {
        if let Some((sheet, x, y, w, h)) = art.portraits.rects.get(a) {
            if let Some(url) = art.portraits.sheets.get(sheet) {
                rect = Some((url.clone(), *x, *y, *w, *h, PORTRAIT_ZOOM, portrait_focus(a)));
            }
        }
    }
    if rect.is_none() {
        if let Some(cl) = cls {
            if let Some(&i) = art.named.get(&format!("center{}", cl.to_lowercase())) {
                if let Some((sheet, x, y, w, h)) = art.rects.get(i) {
                    if let Some(url) = art.sheets.get(sheet) {
                        rect = Some((url.clone(), *x, *y, *w, *h, 1., (0.5, 0.5)));
                    }
                }
            }
        }
    }
    let picture = rect.and_then(|(url, x, y, w, h, zoom, (fx, fy))| {
        // a square of the sprite (centred, or zoomed in on the plate's character)
        let side = (w.min(h) as f32 / zoom) as u32;
        let sx = ((x as f32 + fx * w as f32 - side as f32 / 2.) as u32).clamp(x, x + w - side);
        let sy = ((y as f32 + fy * h as f32 - side as f32 / 2.) as u32).clamp(y, y + h - side);
        images::sprite(&url, (sx, sy, side, side), false)
    });
    let d = div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .border_2()
        .border_color(c(0x8a6f3c))
        .overflow_hidden()
        .bg(gradient(0x3a2d1a, 0x0d0b08))
        .shadow_md()
        .flex()
        .items_center()
        .justify_center();
    match picture {
        Some(p) => d.child(img(p).size_full().rounded_full().object_fit(ObjectFit::Cover)),
        None => d.font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(size * 0.41)).text_color(c(ALLOC)).child(initial),
    }
}

// ---- the Tree spec chips heading Tree, Gems and Items ----

fn bar_row() -> Div {
    div().flex().items_center().flex_wrap().gap_x(px(14.)).gap_y(px(6.)).px(px(20.)).py(px(8.)).min_h(px(52.)).bg(c(SCENE)).border_b_1().border_color(c(EDGE))
}

/// The Tree spec chips: a click makes that spec the current one. `extra` is the section's pickers.
pub fn spec_bar(m: &mut Main, extra: Vec<AnyElement>, cx: &mut Context<Main>) -> Option<AnyElement> {
    let specs = m.build.as_ref().map(|b| (b.specs.iter().map(|s| (s.title.clone(), s.points, s.ascendancy.clone(), s.asc_points)).collect::<Vec<_>>(), b.spec));
    let Some((specs, cur)) = specs.filter(|(s, _)| !s.is_empty()) else {
        if extra.is_empty() {
            return None;
        }
        return Some(bar_row().child(div().flex_1()).child(div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(6.)).children(extra)).into_any_element());
    };
    let chips = specs.into_iter().enumerate().map(|(i, (title, points, asc, ap))| {
        let on = i == cur;
        let mut small = tf("build.specPoints", &[("count", &points)]);
        if let Some(a) = asc {
            small.push_str(&format!(" · {} {ap}", asc_name(&a)));
        }
        div()
            .id(("chip", i))
            .flex_none()
            .flex()
            .flex_col()
            .items_start()
            .px(px(12.))
            .pt(px(4.))
            .pb(px(5.))
            .rounded(px(8.))
            .bg(if on { ca(ALLOC_BG) } else { c(CARD) })
            .border_1()
            .border_color(if on { c(ALLOC) } else { c(EDGE) })
            .text_size(px(12.))
            .line_height(px(15.))
            .text_color(c(DIM))
            .when(!on, |d| d.hover(|s| s.border_color(c(LINE))).cursor_pointer())
            .child(div().max_w(px(240.)).truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).line_height(px(17.)).text_color(if on { c(ALLOC) } else { c(INK) }).child(title))
            .child(small)
            .on_click(cx.listener(move |m, _, _, cx| {
                if i != cur {
                    m.cam.borrow_mut().reset();
                    let _ = core::set_spec(&m.shell, i);
                    cx.notify();
                }
            }))
    });
    let chips = div().id("chips").flex_1().min_w(px(200.)).flex().gap(px(6.)).overflow_x_scroll().track_scroll(&m.scroll("chips")).children(chips);
    Some(
        bar_row()
            .child(div().text_size(px(13.)).text_color(c(PLAN)).whitespace_nowrap().child(t("build.spec")))
            .child(chips)
            .when(!extra.is_empty(), |d| d.child(div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(6.)).children(extra)))
            .into_any_element(),
    )
}

// ---- Tree ----

fn tcard(title: AnyElement, small: Option<String>) -> Div {
    panel(div()).flex_none().px(px(4.)).pb(px(6.)).child(
        div()
            .flex()
            .justify_between()
            .items_baseline()
            .gap(px(10.))
            .mx(px(-4.))
            .mb(px(4.))
            .px(px(12.))
            .pt(px(8.))
            .pb(px(7.))
            .border_b_1()
            .border_color(c(PANEL_RULE))
            .font_family(DISPLAY)
            .font_weight(FontWeight::BOLD)
            .text_size(px(14.))
            .text_color(c(ALLOC))
            .child(title)
            .children(small.map(|s| div().font_family(BODY).font_weight(FontWeight::MEDIUM).text_size(px(12.5)).text_color(c(DIM)).whitespace_nowrap().child(s))),
    )
}

/// A point in a list: (state, mark, name)
fn point_row(m: &mut Main, id: u32, kind: &'static str, mark: AnyElement, name: String, cx: &mut Context<Main>) -> Stateful<Div> {
    let (color, weight, bg) = match kind {
        "taken" => (c(PLAN), FontWeight::NORMAL, None),
        "next" => (c(NEXT), FontWeight::BOLD, Some(ca(NEXT_BG))),
        "refund" => (c(REFUND), FontWeight::NORMAL, None),
        _ => (c(DIM), FontWeight::NORMAL, None),
    };
    let tip = node_tip(m, id);
    let row = div()
        .id(("pt", id as usize))
        .flex()
        .gap(px(10.))
        .items_center()
        .px(px(6.))
        .py(px(3.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(px(15.))
        .text_color(color)
        .font_weight(weight)
        .when_some(bg, |d, bg| d.bg(bg))
        .hover(|s| s.bg(c(SCENE2)))
        .child(div().flex_none().min_w(px(22.)).h(px(20.)).flex().items_center().justify_center().child(mark))
        .child(div().min_w_0().child(name))
        .on_click(cx.listener(move |m, _, _, cx| m.find_node(id, cx)));
    match tip {
        Some(t) => m.tooltip(row, t),
        None => row,
    }
}

fn node_tip(m: &Main, id: u32) -> Option<Tip> {
    let v = &m.build.as_ref()?.view;
    let n = v.nodes.iter().chain(v.asc.iter().flat_map(|a| a.nodes.iter())).find(|n| n.id == id)?;
    Some(Tip::Passive { name: n.n.clone(), refund: n.s == "refund", stats: n.d.clone() })
}

impl Main {
    /// Clicking a point in a list finds it on the tree.
    fn find_node(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(n) = self.build.as_ref().and_then(|b| b.view.nodes.iter().find(|n| n.id == id)) else { return };
        let mut cam = self.cam.borrow_mut();
        cam.zoom = cam.zoom.max(3.);
        cam.center = Some((n.x as f32, n.y as f32));
        drop(cam);
        cx.notify();
    }
}

fn num_badge(n: usize, size: f32, fs: f32) -> AnyElement {
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(c(NEXT))
        .text_color(c(SCENE))
        .font_weight(FontWeight::BOLD)
        .text_size(px(fs))
        .flex()
        .items_center()
        .justify_center()
        .child(n.to_string())
        .into_any_element()
}

pub fn tree(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) -> AnyElement {
    let Some(b) = m.build.clone() else { return empty_with_build_button(cx).into_any_element() };
    let v = &b.view;
    let top = spec_bar(m, Vec::new(), cx);
    if let Some(err) = &v.error {
        return div().flex_1().flex().flex_col().children(top).child(empty(tf("tree.cantDraw", &[("spec", &v.spec), ("why", err)]))).into_any_element();
    }
    if v.total == 0 {
        return div().flex_1().flex().flex_col().children(top).child(empty(tf("tree.noPoints", &[("spec", &v.spec)]))).into_any_element();
    }
    // the column: notices, Next points large, Refunds, the Ascendancy's card, every point
    let mut col: Vec<AnyElement> = Vec::new();
    if let Some(note) = &v.pending_note {
        col.push(
            div()
                .flex()
                .gap(px(6.))
                .items_start()
                .mx(px(4.))
                .mb(px(8.))
                .text_size(px(14.))
                .text_color(c(DIM))
                .child(canvas(|_, _, _| (), |b, _, w, cx| minitree::swatch("pending", b.origin, w, cx)).size(px(15.)).flex_none().mt(px(2.)))
                .child(rich(&tf("corner.pendingRefund", &[("nodes", note)]), None))
                .into_any_element(),
        );
    }
    for n in &v.notices {
        col.push(div().mx(px(4.)).mb(px(8.)).text_size(px(14.)).text_color(c(DIM)).child(n.clone()).into_any_element());
    }
    let by: HashMap<u32, &poe_tracker_core::tree::DrawnNode> = v.nodes.iter().map(|n| (n.id, n)).collect();
    let nexts: Vec<_> = b.points.iter().filter(|p| !p.taken).take(v.next.len()).collect();
    if !nexts.is_empty() {
        let mut card = tcard(div().child(t("tree.next")).into_any_element(), Some(tf("tree.toGo", &[("count", &(v.total - v.done))])));
        let mut list = div().flex().flex_col().gap(px(6.)).p(px(4.));
        for (i, p) in nexts.iter().enumerate() {
            let stat = by.get(&p.id).and_then(|n| n.d.first()).cloned();
            let id = p.id;
            let tip = node_tip(m, id);
            let row = div()
                .id(("next", i))
                .flex()
                .gap(px(10.))
                .items_center()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(ca(NEXT_BG))
                .border_1()
                .border_color(ca(0x8888ff59))
                .hover(|s| s.bg(ca(0x8888ff33)))
                .cursor_pointer()
                .child(num_badge(i + 1, 24., 13.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_color(c(INK)).font_weight(FontWeight::BOLD).line_height(px(19.)).child(p.name.clone()))
                        .children(stat.map(|s| div().mt(px(1.)).text_color(c(IMOD)).text_size(px(12.5)).line_height(px(16.)).child(s))),
                )
                .on_click(cx.listener(move |m, _, _, cx| m.find_node(id, cx)));
            let row = match tip {
                Some(t) => m.tooltip(row, t),
                None => row,
            };
            list = list.child(row);
        }
        card = card.child(list);
        col.push(card.into_any_element());
    }
    // the Refunds as drawn on the tree (the Ascendancy's too), so clicking one finds it like any point
    let mut refunded: Vec<_> = v.nodes.iter().chain(v.asc.iter().flat_map(|a| a.nodes.iter())).filter(|n| n.s == "refund").collect();
    refunded.sort_by(|a, b| a.n.cmp(&b.n));
    if !refunded.is_empty() {
        let mut card = tcard(div().child(tf("tree.refunds", &[("count", &refunded.len())])).into_any_element(), None);
        let rows: Vec<_> = refunded.iter().map(|r| (r.id, r.n.clone())).collect();
        for (id, name) in rows {
            let mark = div().text_size(px(14.)).child("✕").into_any_element();
            card = card.child(point_row(m, id, "refund", mark, name, cx));
        }
        col.push(card.into_any_element());
    }
    // the Ascendancy: its own small tree (a card in the column, not over the tree) and its points, numbered apart
    if let Some(a) = &v.asc {
        let width = if window.viewport_size().width <= px(1000.) { 234. } else { 294. };
        let mut card = panel(div()).flex_none().px(px(4.)).pb(px(6.));
        card = card.child(
            div()
                .flex()
                .justify_between()
                .gap(px(8.))
                .mx(px(-4.))
                .mb(px(4.))
                .px(px(12.))
                .pt(px(8.))
                .pb(px(7.))
                .border_b_1()
                .border_color(c(PANEL_RULE))
                .font_family(DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(14.))
                .text_color(c(ALLOC))
                .child(asc_name(&a.name).to_string())
                .child(div().font_family(BODY).font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).text_color(c(DIM)).child(format!("{} / {}", a.done, a.total))),
        );
        card = card.child(asc_inset(a.clone(), v.pending.clone(), width, true));
        let mut k = 0;
        let pts = b.asc_points.clone();
        for p in pts {
            let (kind, mark) = if p.taken {
                ("taken", icon(Icon::Check, 14., c(ALLOC)).into_any_element())
            } else {
                k += 1;
                ("next", num_badge(k, 20., 12.))
            };
            card = card.child(point_row(m, p.id, kind, mark, p.name.clone(), cx));
        }
        col.push(card.into_any_element());
    }
    let mut every = tcard(div().child(t("tree.everyPoint")).into_any_element(), Some(format!("{} / {}", v.done, v.total)));
    let mut n = 0;
    let next_count = v.next.len();
    for p in b.points.clone() {
        let (kind, mark) = if p.taken {
            ("taken", icon(Icon::Check, 14., c(ALLOC)).into_any_element())
        } else {
            n += 1;
            if n <= next_count {
                ("next", num_badge(n, 20., 12.))
            } else {
                ("later", div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(c(PLAN)).child(n.to_string()).into_any_element())
            }
        };
        every = every.child(point_row(m, p.id, kind, mark, p.name.clone(), cx));
    }
    col.push(every.into_any_element());
    let narrow = window.viewport_size().width <= px(1000.);
    let aside = div()
        .id("tcol")
        .w(px(if narrow { 260. } else { 320. }))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(12.))
        .bg(c(0x0e0c09))
        .border_l_1()
        .border_color(c(EDGE))
        .overflow_y_scroll()
        .track_scroll(&m.scroll("tcol"))
        .children(col);
    let stage = stage(m, b.view.clone(), cx);
    div().flex_1().flex().flex_col().min_h_0().children(top).child(div().flex_1().flex().min_h_0().child(stage).child(aside)).into_any_element()
}

/// The Ascendancy's own small tree at a fixed frame (the mouse never zooms or drags it).
pub fn asc_inset(a: poe_tracker_core::tree::AscView, pending: Vec<u32>, width: f32, names: bool) -> impl IntoElement {
    let (x0, y0, x1, y1) = a.bounds;
    let ratio = ((y1 - y0) as f32 / ((x1 - x0) as f32).max(1.)).clamp(0.6, 1.2);
    canvas(
        |_, _, _| (),
        move |bounds, _, w, cx| {
            let mut cam = minitree::Camera::new(1.);
            let t = Tree::asc(&a, &pending);
            let o = Opts { all: true, names, size: 0.5, art: false, lead: false };
            let Some(f) = minitree::frame_for(&t, f32::from(bounds.size.width), f32::from(bounds.size.height), &mut cam, o) else { return };
            minitree::paint(&t, Xf::new(f, bounds), o, w, cx);
        },
    )
    .w(px(width - 8.))
    .h(px((width - 8.) * ratio))
}

/// The big tree, with GGG's art under it once loaded, scroll to zoom and drag to move.
fn stage(m: &mut Main, view: poe_tracker_core::tree::PanelView, cx: &mut Context<Main>) -> impl IntoElement {
    let cam = m.cam.clone();
    let hits = m.hits.clone();
    let dragging = cam.borrow().drag.is_some();
    let art = crate::treeart::ready();
    let v2 = view.clone();
    let draw = canvas(
        |_, _, _| (),
        move |bounds, _, w, cx| {
            let t = Tree::of(&v2);
            let o = Opts { art, ..Opts::default() };
            let mut cam = cam.borrow_mut();
            cam.screen = Some(bounds);
            let Some(f) = minitree::frame_for(&t, f32::from(bounds.size.width), f32::from(bounds.size.height), &mut cam, o) else { return };
            drop(cam);
            let xf = Xf::new(f, bounds);
            if art {
                let states: HashMap<u32, &'static str> = v2.nodes.iter().map(|n| (n.id, n.s)).collect();
                crate::treeart::paint(xf, &states, w);
            }
            w.with_content_mask(Some(gpui::ContentMask { bounds }), |w| {
                *hits.borrow_mut() = minitree::paint(&t, xf, o, w, cx);
            });
        },
    )
    .size_full();
    let zoom = |id: &'static str, ic: Icon, hint: String, m: &mut Main, cx: &mut Context<Main>| {
        let b = button(id, icon(ic, 15., c(ALLOC)), true, false).size(px(32.)).p(px(0.)).bg(ca(0x15130feb));
        let b = m.hint(b, hint, cx);
        b.on_click(cx.listener(move |m, _, _, cx| {
            {
                let mut cam = m.cam.borrow_mut();
                match id {
                    "zin" => cam.zoom = (cam.zoom * 1.5).min(minitree::MAX_ZOOM),
                    "zout" => {
                        let min = cam.min;
                        cam.zoom = (cam.zoom / 1.5).max(min)
                    }
                    _ => cam.reset(),
                }
            }
            cx.notify();
        }))
    };
    let zin = zoom("zin", Icon::Plus, t("tree.zoomIn"), m, cx);
    let zout = zoom("zout", Icon::Minus, t("tree.zoomOut"), m, cx);
    let zfit = zoom("zfit", Icon::Fit, t("tree.zoomFit"), m, cx);
    m.tip_seq += 1;
    let tip_id = m.tip_seq;
    div()
        .id("stage")
        .flex_1()
        .relative()
        .min_w_0()
        .overflow_hidden()
        .cursor(if dragging { gpui::CursorStyle::ClosedHand } else { gpui::CursorStyle::OpenHand })
        .child(draw)
        .child(div().absolute().left(px(12.)).bottom(px(10.)).right(px(60.)).text_color(c(PLAN)).text_size(px(12.5)).child(t("tree.hint")))
        .child(div().absolute().right(px(12.)).bottom(px(12.)).flex().flex_col().gap(px(4.)).child(zin).child(zout).child(zfit))
        .on_scroll(cx.listener(|m, e: &ScrollEvent, window, cx| {
            let (dy, lines) = match e.delta {
                gpui::ScrollDelta::Lines(p) => (-p.y * 1., true),
                gpui::ScrollDelta::Pixels(p) => (-f32::from(p.y), false),
            };
            if m.cam.borrow_mut().wheel(e.position, dy, lines) {
                cx.notify();
            }
            let _ = window;
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|m, e: &MouseDownEvent, _, cx| {
                m.cam.borrow_mut().start_drag(e.position);
                m.hide_tip(cx);
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(move |m, e: &MouseMoveEvent, _, cx| {
            if m.cam.borrow().drag.is_some() {
                if e.pressed_button != Some(MouseButton::Left) {
                    m.cam.borrow_mut().end_drag();
                } else {
                    m.cam.borrow_mut().drag_to(e.position);
                }
                cx.notify();
                return;
            }
            // hover details: name and stats (a mastery's chosen effect)
            let hit = minitree::hit(&m.hits.borrow(), e.position);
            match hit.and_then(|id| node_tip(m, id)) {
                Some(t) => m.show_tip(tip_id, t, cx),
                None => m.hide_tip_of(tip_id, cx),
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|m, _: &MouseUpEvent, _, cx| {
                if m.cam.borrow_mut().end_drag() {
                    cx.notify();
                }
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|m, _: &MouseUpEvent, _, cx| {
                if m.cam.borrow_mut().end_drag() {
                    cx.notify();
                }
            }),
        )
        .on_hover(cx.listener(move |m, on: &bool, _, cx| {
            if !on {
                m.hide_tip_of(tip_id, cx);
            }
        }))
}

// ---- Prices (poe.ninja, when the player asks) ----

/// One row's price; `from`: what makes it (a unique's picked mods) isn't priced.
fn price_tag(m: &mut Main, pr: Option<&Price>, p: &PricesView, from: bool, cx: &mut Context<Main>) -> Option<AnyElement> {
    let pr = pr?;
    let few = pr.listings < p.few;
    let tip = [tf("prices.source", &[("count", &pr.listings)]), pr.what.clone(), if few { t("prices.fewHint") } else { String::new() }, if from { t("prices.fromHint") } else { String::new() }]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    m.tip_seq += 1;
    let el = div()
        .id(("price", m.tip_seq as usize))
        .flex()
        .gap(px(4.))
        .items_baseline()
        .whitespace_nowrap()
        .text_size(px(13.))
        .font_weight(if few { FontWeight::MEDIUM } else { FontWeight::SEMIBOLD })
        .text_color(if few { c(DIM) } else { c(IUNIQUE) })
        .when(from, |d| d.child(div().text_color(c(DIM)).font_weight(FontWeight::NORMAL).child(t("prices.from"))))
        .child(format!("{}{}", money(pr.chaos, p.divine), if few { "?" } else { "" }));
    Some(m.hint(el, tip, cx).into_any_element())
}

/// The Check prices button with what the last check found; `total`: (label, chaos) once priced.
fn price_bar(m: &mut Main, p: &PricesView, total: (String, f64), cx: &mut Context<Main>) -> Option<AnyElement> {
    if !p.can {
        return None;
    }
    let label = t(if p.busy {
        "prices.checking"
    } else if p.at.is_some() {
        "prices.again"
    } else {
        "prices.check"
    });
    let b = small_button("prices", label, p.busy).on_click(cx.listener(|m, _, _, cx| {
        core::check_prices(&m.shell);
        cx.notify();
    }));
    let b = m.hint(b, t("prices.hint"), cx);
    let mut d = div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(6.)).text_size(px(13.5)).text_color(c(DIM)).child(b);
    if let Some(at) = p.at {
        d = d.child(div().flex().gap(px(4.)).child(total.0).child(div().text_color(c(IUNIQUE)).font_weight(FontWeight::BOLD).child(format!("≈ {}", money(total.1, p.divine)))));
        d = d.child(tf("prices.asOf", &[("when", &ago(at))]));
    }
    if let Some(e) = &p.error {
        d = d.child(div().text_color(c(REFUND)).child(e.clone()));
    }
    Some(d.into_any_element())
}

// ---- Gems ----

/// A gem state: a drawn icon and a word, never colour alone. The ones to act on are filled chips.
pub fn mark(st: &str) -> AnyElement {
    let (ic, color, bg, border) = match st {
        "had" => (Icon::Check, ALLOC, None, None),
        "missing" => (Icon::Plus, NEXT, Some(NEXT_BG), Some(0x8888ff80)),
        "unlinked" => (Icon::Unlink, UNLINKED, Some(UNLINKED_BG), Some(0xe09a4f80)),
        "remove" => (Icon::Minus, REFUND, Some(REFUND_BG), Some(0xe8574b80)),
        _ => (Icon::Ring, PLAN, None, None),
    };
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .pl(px(if bg.is_some() { 6. } else { 4. }))
        .pr(px(9.))
        .py(px(1.))
        .rounded_full()
        .border_1()
        .border_color(border.map_or(gpui::transparent_black(), ca))
        .when_some(bg, |d, bg| d.bg(ca(bg)))
        .text_color(c(color))
        .font_weight(if st == "optional" { FontWeight::SEMIBOLD } else { FontWeight::BOLD })
        .text_size(px(13.))
        .line_height(px(19.))
        .whitespace_nowrap()
        .child(icon(ic, 14., c(color)))
        .child(t(&format!("gemState.{st}")))
        .into_any_element()
}

#[derive(Deserialize)]
struct GemTables {
    #[serde(rename = "GemIcons")]
    icons: HashMap<String, String>,
    #[serde(rename = "GemColours")]
    colours: HashMap<String, String>,
}

fn gem_tables() -> &'static GemTables {
    static T: OnceLock<GemTables> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../assets/gem-icons.json")).expect("bundled gem-icons.json"))
}

fn gem_key(n: &str) -> String {
    let l = n.trim().to_lowercase();
    l.strip_suffix(" support").map(str::to_string).unwrap_or(l)
}

/// The socketed gem's own picture, else GGG's picture for the gem's name.
pub fn gem_icon(name: &str, own: Option<&str>, size: f32, dim: bool) -> AnyElement {
    let url = own.filter(|s| !s.is_empty()).map(str::to_string).or_else(|| gem_tables().icons.get(&gem_key(name)).map(|a| format!("https://web.poecdn.com/image/{a}.png")));
    match url.and_then(|u| images::gem(&u)) {
        Some(i) => img(i).size(px(size)).flex_none().object_fit(ObjectFit::Contain).when(dim, |i| i.opacity(0.3).grayscale(true)).into_any_element(),
        None => div().size(px(size)).flex_none().into_any_element(),
    }
}

fn gem_colour(n: &str) -> u32 {
    match gem_tables().colours.get(&gem_key(n)).map(String::as_str) {
        Some("r") => 0xc0483e,
        Some("g") => 0x6aa84a,
        Some("b") => 0x5370e0,
        _ => 0xd6d6d6,
    }
}

fn lq(l: Option<u32>, q: Option<u32>) -> String {
    match l {
        None => "—".into(),
        Some(l) => format!("{l}/{}", q.unwrap_or(0)),
    }
}

struct Sock {
    name: String,
    icon: Option<String>,
    main: bool,
    state: &'static str,
    tip: Tip,
}

/// Sockets laid out as the game draws them on an item: two columns, snaking left→right, then
/// down, then right→left. `linked` joins each socket to the one before with a gold link, broken
/// and dashed for an unlinked gem; the gems to remove aren't linked to anything.
fn frame(m: &mut Main, list: Vec<Sock>, linked: bool) -> AnyElement {
    let (step, size, pad) = (50., 38., 8.);
    let pos: Vec<(usize, usize)> = (0..list.len()).map(|i| {
        let r = i / 2;
        (r, if r % 2 == 1 { 1 - i % 2 } else { i % 2 })
    }).collect();
    let cols = if list.len() > 1 { 2 } else { 1 };
    let rows = list.len().div_ceil(2);
    let mut f = div()
        .relative()
        .flex_none()
        .w(px(pad * 2. + (cols - 1) as f32 * step + size))
        .h(px(pad * 2. + (rows.max(1) - 1) as f32 * step + size))
        .bg(c(0x0a0907))
        .border_1()
        .border_color(c(PANEL_RULE))
        .rounded(px(4.));
    if linked {
        for i in 1..list.len() {
            let (a, b) = (pos[i - 1], pos[i]);
            let broken = list[i].state == "unlinked";
            let link = if a.0 == b.0 {
                let d = div().absolute().left(px(pad + size - 5.)).top(px(pad + a.0 as f32 * step + size / 2. - 4.)).w(px(step - size + 10.));
                if broken {
                    d.mt(px(3.)).h(px(0.)).border_t_2().border_dashed().border_color(c(UNLINKED))
                } else {
                    d.h(px(8.)).rounded(px(2.)).bg(gradient(0xe2c98f, 0x8a6f3c))
                }
            } else {
                let d = div().absolute().left(px(pad + b.1 as f32 * step + size / 2. - 4.)).top(px(pad + a.0 as f32 * step + size - 5.)).h(px(step - size + 10.));
                if broken {
                    d.ml(px(3.)).w(px(0.)).border_l_2().border_dashed().border_color(c(UNLINKED))
                } else {
                    d.w(px(8.)).rounded(px(2.)).bg(gradient(0xe2c98f, 0x8a6f3c))
                }
            };
            f = f.child(link);
        }
    }
    for (i, s) in list.into_iter().enumerate() {
        let (r, col) = pos[i];
        let ring = gem_colour(&s.name);
        let sock = div()
            .id(("sock", m.tip_seq as usize * 100 + i))
            .absolute()
            .left(px(pad + col as f32 * step))
            .top(px(pad + r as f32 * step))
            .size(px(38.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .border(px(if s.state == "optional" { 2. } else { 3. }))
            .border_color(c(ring))
            .when(s.state == "missing", |d| d.border_dashed().bg(c(SCENE)))
            .when(s.state != "missing", |d| d.bg(gradient(0x1a1712, 0x070605)))
            .when(s.state == "optional", |d| d.opacity(0.8))
            .when(s.state == "remove", |d| d.opacity(0.85))
            .when(s.main, |d| d.shadow(vec![gpui::BoxShadow { color: c(ALLOC), offset: gpui::point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(3.5), inset: false }]))
            .child(gem_icon(&s.name, s.icon.as_deref(), 28., s.state == "missing"));
        f = f.child(m.tooltip(sock, s.tip));
    }
    m.tip_seq += 1;
    f.into_any_element()
}

fn gcard(title: AnyElement, small: String, remove: bool) -> Div {
    panel(div()).when(remove, |d| d.border_color(ca(0xe8574b99))).px(px(14.)).pb(px(10.)).child(
        div()
            .flex()
            .justify_between()
            .items_baseline()
            .gap(px(8.))
            .mx(px(-14.))
            .mb(px(4.))
            .px(px(14.))
            .pt(px(8.))
            .pb(px(7.))
            .border_b_1()
            .border_color(c(PANEL_RULE))
            .font_family(DISPLAY)
            .font_weight(FontWeight::BOLD)
            .text_size(px(15.))
            .text_color(if remove { c(REFUND) } else { c(ALLOC) })
            .child(div().min_w_0().truncate().child(title))
            .child(div().font_family(BODY).font_weight(FontWeight::MEDIUM).text_size(px(12.5)).text_color(c(DIM)).whitespace_nowrap().child(small)),
    )
}

/// Click a gem's name to copy it, say for a vendor's or the stash's search.
pub fn copy_name(m: &mut Main, name: &str, cx: &mut Context<Main>) -> AnyElement {
    let n = name.to_string();
    let copied = m.copied.as_ref().is_some_and(|(s, _)| *s == n);
    m.tip_seq += 1;
    let el = div()
        .id(("copy", m.tip_seq as usize))
        .cursor(gpui::CursorStyle::DragCopy)
        .rounded(px(3.))
        .hover(|s| s.text_color(c(ALLOC)).underline())
        .child(n.clone())
        .on_click(cx.listener(move |m, _, _, cx| m.copy(&n, cx)));
    let el = m.hint(el, t("guide.clickToCopy"), cx);
    div()
        .flex()
        .items_baseline()
        .min_w_0()
        .child(el)
        .when(copied, |d| d.child(div().ml(px(6.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ALLOC)).child(t("guide.copied"))))
        .into_any_element()
}

pub fn gems(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) -> AnyElement {
    let Some(v) = m.gems.take() else { return empty_with_build_button(cx).into_any_element() };
    let width = (f32::from(window.viewport_size().width) - 40.).min(1100.);
    let cols = ((width + 12.) / 412.).floor().max(1.);
    m.gem_card = (width - (cols - 1.) * 12.) / cols;
    let out = gems_of(m, &v, cx);
    m.gems = Some(v);
    out
}

fn gems_of(m: &mut Main, v: &poe_tracker_core::app::GemsView, cx: &mut Context<Main>) -> AnyElement {
    let chosen = v.chosen.map(chosen_name).unwrap_or("none");
    let how = tf(&format!("gems.how.{chosen}"), &[("spec", &v.spec)]);
    let mut extra: Vec<AnyElement> = Vec::new();
    if !v.skill_sets.is_empty() {
        extra.push(m.skill_select.clone().into_any_element());
        extra.push(div().text_size(px(13.)).text_color(c(DIM)).child(how).into_any_element());
    }
    if chosen == "picked" {
        extra.push(small_button("followSpec", t("common.followSpec"), false).on_click(cx.listener(|m, _, _, _| drop(core::set_skill_set(&m.shell, None)))).into_any_element());
    }
    let asof = if v.busy {
        t("gems.importingGems")
    } else {
        v.as_of.map(|a| tf("gems.gemsAsOf", &[("when", &ago(a))])).unwrap_or_default()
    };
    let old = v.as_of.is_some_and(|a| core::now_secs().saturating_sub(a) > 600);
    if !asof.is_empty() {
        let a = div()
            .id("asof")
            .text_size(px(13.))
            .font_weight(if old { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
            .text_color(if old { c(REFUND) } else { c(DIM) })
            .whitespace_nowrap()
            .child(asof);
        extra.push(m.hint(a, t("gems.source"), cx).into_any_element());
    }
    let top = spec_bar(m, extra, cx);
    let c_ = v.comparison.as_ref();
    let groups = c_.map(|c| &c.groups).unwrap_or(&v.groups);
    let mut parts: Vec<AnyElement> = Vec::new();
    if let Some(n) = &v.notice {
        parts.push(gnote(n.clone(), false).into_any_element());
    }
    if let Some(sw) = &v.swap {
        parts.push(crate::guide_parts::gem_swap(sw, 14., None).mb(px(12.)).into_any_element());
    }
    {
        // what's left to buy: the missing gems once imported, else the whole Skill set; optional picks left out
        let total: f64 = groups
            .iter()
            .flat_map(|g| &g.gems)
            .filter(|r| r.price.is_some() && if c_.is_some() { r.status == Status::Missing } else { r.status != Status::Optional })
            .map(|r| r.price.as_ref().map_or(0., |p| p.chaos))
            .sum();
        let label = t(if c_.is_some() { "prices.missingGems" } else { "prices.skillSet" });
        parts.extend(price_bar(m, &v.prices, (label, total), cx));
    }
    if let Some(cmp) = c_ {
        let n = &cmp.counts;
        if n.missing + n.unlinked + n.remove == 0 {
            parts.push(gnote_ok(t("gems.allMatchSet")).into_any_element());
        } else {
            let count = |k: &str, n: usize| div().flex().items_center().gap(px(8.)).child(mark(k)).child(div().mr(px(8.)).text_color(c(INK)).font_weight(FontWeight::BOLD).text_size(px(15.)).child(n.to_string()));
            parts.push(div().flex().flex_wrap().gap(px(10.)).items_center().text_size(px(14.)).text_color(c(DIM)).child(count("missing", n.missing)).child(count("unlinked", n.unlinked)).child(count("remove", n.remove)).into_any_element());
        }
    }
    // each socket group a card: its sockets as the game lays them out on an item, the gem list beside them
    let mut cards: Vec<AnyElement> = Vec::new();
    let flush = |cards: &mut Vec<AnyElement>, parts: &mut Vec<AnyElement>| {
        if !cards.is_empty() {
            parts.push(div().flex().flex_wrap().gap(px(12.)).items_start().children(std::mem::take(cards)).into_any_element());
        }
    };
    let compared = c_.is_some();
    for g in groups {
        if g.heading {
            flush(&mut cards, &mut parts);
            parts.push(div().mt(px(14.)).mx(px(2.)).font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)).text_color(c(ALLOC)).child(g.title.clone()).into_any_element());
            continue;
        }
        let main = g.gems.iter().position(|r| !r.support);
        let state_of = |r: &poe_tracker_core::gems::GemRow| -> &'static str {
            match (compared, r.status) {
                (_, Status::Optional) => "optional",
                (false, _) => "plain",
                (true, s) => status_name(s),
            }
        };
        let socks: Vec<Sock> = g
            .gems
            .iter()
            .enumerate()
            .map(|(i, r)| Sock {
                name: r.have_name.clone().unwrap_or_else(|| r.name.clone()),
                icon: r.have_icon.clone(),
                main: Some(i) == main,
                state: state_of(r),
                tip: Tip::Gem {
                    name: r.name.clone(),
                    have: r.have_name.clone(),
                    support: r.support,
                    state: compared.then(|| status_name(r.status).to_string()),
                    want: Some(lq(Some(r.want_level), Some(r.want_quality))),
                    mine: compared.then(|| lq(r.have_level, r.have_quality)),
                    slot: None,
                },
            })
            .collect();
        let sockets = frame(m, socks, true);
        let mut list = div().flex_1().min_w_0().flex().flex_col().gap(px(1.));
        for (i, r) in g.gems.iter().enumerate() {
            let st = state_of(r);
            let levels = format!("{} {}{}", t("section.build"), lq(Some(r.want_level), Some(r.want_quality)), if compared { format!(" · {} {}", t("gems.yours"), lq(r.have_level, r.have_quality)) } else { String::new() });
            let shown: Option<AnyElement> = match st {
                "plain" => None,
                "had" => Some(icon(Icon::Check, 14., c(ALLOC)).into_any_element()),
                _ => {
                    let mut d = div().flex().items_center().gap(px(4.)).child(mark(st));
                    if st == "optional" && r.socketed {
                        d = d.child(div().text_size(px(12.)).text_color(c(DIM)).child(t("gems.socketed")));
                    }
                    Some(d.into_any_element())
                }
            };
            let name = copy_name(m, &r.name, cx);
            let nm = div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(px(4.))
                .overflow_hidden()
                .when(Some(i) == main, |d| d.font_weight(FontWeight::BOLD))
                .when(r.support, |d| d.pl(px(10.)))
                .when(st == "missing" || st == "optional", |d| d.text_color(c(DIM)))
                .child(name)
                .children(r.have_name.as_ref().map(|h| div().text_color(c(DIM)).text_size(px(13.)).whitespace_nowrap().child(format!("({h})"))));
            m.tip_seq += 1;
            let lv = div()
                .id(("lv", m.tip_seq as usize))
                .flex_none()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(PLAN))
                .child(match (compared, r.have_level) {
                    (true, Some(h)) => format!("{h}/{}", r.want_level),
                    _ => r.want_level.to_string(),
                });
            let lv = m.hint(lv, levels, cx);
            let price = price_tag(m, r.price.as_ref(), &v.prices, false, cx);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(4.))
                    .py(px(3.))
                    .text_size(px(14.))
                    .hover(|s| s.bg(c(SCENE2)))
                    .child(nm)
                    .child(lv)
                    .children(price)
                    .children(shown.map(|s| div().flex_none().child(s))),
            );
        }
        let slot = if g.slot.is_empty() { String::new() } else { format!("{} · ", g.slot) };
        cards.push(
            gcard(div().child(g.title.clone()).into_any_element(), format!("{slot}{}", tf("gems.links", &[("count", &g.gems.len())])), false)
                .w(px(m.gem_card))
                .child(div().flex().gap(px(12.)).items_start().pt(px(6.)).child(sockets).child(list))
                .into_any_element(),
        );
    }
    if let Some(cmp) = c_.filter(|c| !c.remove.is_empty()) {
        let socks = cmp
            .remove
            .iter()
            .map(|x| Sock {
                name: x.name.clone(),
                icon: Some(x.icon.clone()),
                main: false,
                state: "remove",
                tip: Tip::Gem { name: x.name.clone(), have: None, support: false, state: Some("remove".into()), want: None, mine: Some(lq(Some(x.level), Some(x.quality))), slot: Some(x.slot.clone()) },
            })
            .collect();
        let sockets = frame(m, socks, false);
        let mut list = div().flex_1().min_w_0().flex().flex_col().gap(px(1.));
        for x in &cmp.remove {
            let name = copy_name(m, &x.name, cx);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(4.))
                    .py(px(3.))
                    .text_size(px(14.))
                    .child(div().flex_1().min_w_0().flex().gap(px(4.)).child(name).child(div().text_color(c(DIM)).text_size(px(13.)).child(format!("· {}", x.slot))))
                    .child(div().text_size(px(12.5)).text_color(c(PLAN)).child(x.level.to_string()))
                    .child(mark("remove")),
            );
        }
        cards.push(gcard(div().child(t("gemState.remove")).into_any_element(), t("gems.removeHint"), true).w(px(m.gem_card)).child(div().flex().gap(px(12.)).items_start().pt(px(6.)).child(sockets).child(list)).into_any_element());
    }
    flush(&mut cards, &mut parts);
    let body = div()
        .id("gemsbody")
        .flex_1()
        .overflow_y_scroll()
        .track_scroll(&m.scroll("gems"))
        .px(px(20.))
        .pt(px(18.))
        .pb(px(32.))
        .child(div().w_full().max_w(px(1100.)).mx_auto().flex().flex_col().gap(px(10.)).children(parts));
    div().flex_1().flex().flex_col().min_h_0().children(top).child(body).into_any_element()
}

fn chosen_name(c: poe_tracker_core::gems::Chosen) -> &'static str {
    use poe_tracker_core::gems::Chosen;
    match c {
        Chosen::Paired => "paired",
        Chosen::Active => "active",
        Chosen::Picked => "picked",
    }
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Had => "had",
        Status::Missing => "missing",
        Status::Unlinked => "unlinked",
        Status::Optional => "optional",
    }
}

fn gnote(text: String, ok: bool) -> Div {
    div()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .text_size(px(14.))
        .bg(if ok { ca(ALLOC_BG) } else { c(CARD) })
        .border_1()
        .border_color(if ok { ca(0xd9b45a80) } else { c(EDGE) })
        .text_color(if ok { c(ALLOC) } else { c(DIM) })
        .child(text)
}

fn gnote_ok(text: String) -> Div {
    gnote(String::new(), true).flex().items_center().gap(px(6.)).child(mark("had")).child(text)
}

// ---- Items ----

#[derive(Deserialize)]
struct ItemTable {
    #[serde(rename = "ItemIcons")]
    icons: ItemIcons,
}

#[derive(Deserialize)]
struct ItemIcons {
    bases: HashMap<String, String>,
    uniques: HashMap<String, String>,
}

fn item_icons() -> &'static (ItemIcons, Vec<String>) {
    static T: OnceLock<(ItemIcons, Vec<String>)> = OnceLock::new();
    T.get_or_init(|| {
        let t: ItemTable = serde_json::from_str(include_str!("../assets/item-icons.json")).expect("bundled item-icons.json");
        let mut names: Vec<String> = t.icons.bases.keys().cloned().collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        (t.icons, names)
    })
}

/// An item's picture on GGG's image server: the unique's art, else its base's (as named, without
/// PoB's " (…)" suffix, or the longest base name inside a magic item's name).
fn item_art(r: &Row) -> Option<String> {
    let (i, names) = item_icons();
    if r.rarity == Rarity::Unique {
        let n = r.title.strip_prefix("Foulborn ").unwrap_or(&r.title).to_lowercase();
        if let Some(u) = i.uniques.get(&n) {
            return Some(u.clone());
        }
    }
    let base = if !r.base.is_empty() {
        r.base.clone()
    } else if matches!(r.rarity, Rarity::Rare | Rarity::Unique) {
        r.subtitle.clone()
    } else {
        String::new()
    }
    .to_lowercase();
    if let Some(b) = i.bases.get(&base) {
        return Some(b.clone());
    }
    if let Some(bare) = base.find(" (").map(|k| &base[..k]) {
        if let Some(b) = i.bases.get(bare) {
            return Some(b.clone());
        }
    }
    let name = r.title.to_lowercase();
    names.iter().find(|b| name.contains(b.as_str())).and_then(|b| i.bases.get(b)).cloned()
}

fn rarity_color(r: Rarity) -> Hsla {
    c(match r {
        Rarity::Normal => INORMAL,
        Rarity::Magic => NEXT,
        Rarity::Rare => IRARE,
        Rarity::Unique => IUNIQUE,
    })
}

/// A picture: the item's art in a well tinted by rarity; empty slots dashed. `one`: a paperdoll
/// slot, which shows one place of an item that fills several, so no ×N.
fn item_pic(r: Option<&Row>, one: bool) -> Div {
    let well = div().relative().flex().items_center().justify_center().overflow_hidden().rounded(px(3.)).border_1();
    let Some(r) = r else {
        return well.border_dashed().border_color(c(PANEL_RULE)).child(icon(Icon::Glyph, 14., c(FAINT)));
    };
    let url = item_art(r).map(|a| format!("https://web.poecdn.com/image/{a}.png"));
    let pic = url.as_ref().and_then(|u| if r.slot.starts_with("Flask") { images::flask(u) } else { images::whole(u) });
    let (border, bg) = match r.rarity {
        Rarity::Unique => (ca(0xcf7a3c99), gradient(0x2a1a0d, 0x080706)),
        Rarity::Rare => (ca(0xffff7759), gradient(0x1d1912, 0x080706)),
        Rarity::Magic => (ca(0x8888ff73), gradient(0x1d1912, 0x080706)),
        Rarity::Normal => (c(PANEL_RULE), gradient(0x1d1912, 0x080706)),
    };
    let well = well.border_color(border).bg(bg);
    let well = match pic {
        Some(p) => well.child(img(p).size(gpui::relative(0.92)).object_fit(ObjectFit::Contain)),
        None => well.child(icon(Icon::Glyph, 18., c(FAINT))),
    };
    well.when(r.copies > 1 && !one, |d| {
        d.child(div().absolute().right(px(1.)).bottom(px(0.)).px(px(3.)).rounded(px(3.)).bg(ca(0x000000bf)).text_size(px(10.5)).line_height(px(14.)).font_weight(FontWeight::BOLD).text_color(c(ALLOC)).child(format!("×{}", r.copies)))
    })
}

fn kind_name(k: Option<poe_tracker_core::items::Kind>) -> Option<&'static str> {
    use poe_tracker_core::items::Kind;
    Some(match k? {
        Kind::Crafted => "crafted",
        Kind::Enchant => "enchant",
        Kind::Fractured => "fractured",
        Kind::Custom => "custom",
        Kind::Exarch => "exarch",
        Kind::Eater => "eater",
        Kind::Mutated => "mutated",
    })
}

fn imods(lines: &[poe_tracker_core::items::ModRow]) -> Div {
    div().flex().flex_col().children(lines.iter().map(|m| {
        let kind = kind_name(m.kind);
        let off = m.searched == Some(false);
        let color = if off {
            c(DIM)
        } else {
            match kind {
                Some("crafted") | Some("enchant") => c(ICRAFT),
                Some("fractured") => c(IFRAC),
                _ => c(IMOD),
            }
        };
        let mut d = div().py(px(1.)).text_color(color).child(m.text.clone());
        if let Some(k) = kind.filter(|k| ["crafted", "enchant", "fractured"].contains(k)) {
            d = d.child(div().text_size(px(12.)).text_color(c(PLAN)).child(t(&format!("items.kind.{k}"))));
        }
        if off {
            d = d.child(div().text_size(px(12.)).text_color(c(PLAN)).child(format!("· {}", t("items.notSearched"))));
        }
        d.flex().flex_wrap().gap_x(px(6.)).items_baseline()
    }))
}

// the paperdoll: gear where the game's inventory puts it (8 × 6 cells), then the flask and jewel rows
/// A slot's grid area in the paperdoll: row start, column start, row end, column end.
type Area = (u16, u16, u16, u16);
const DOLL: [(&str, Area); 13] = [
    ("Weapon 1", (1, 1, 5, 3)),
    ("Weapon 2", (1, 7, 5, 9)),
    ("Helmet", (1, 4, 3, 6)),
    ("Amulet", (2, 6, 3, 7)),
    ("Ring 1", (3, 3, 4, 4)),
    ("Body Armour", (3, 4, 6, 6)),
    ("Ring 2", (3, 6, 4, 7)),
    ("Ring 3", (4, 3, 5, 4)),
    ("Gloves", (5, 1, 7, 3)),
    ("Belt", (6, 4, 7, 6)),
    ("Boots", (5, 7, 7, 9)),
    ("Graft 1", (5, 3, 6, 4)),
    ("Graft 2", (4, 6, 5, 7)),
];
const OPTIONAL_SLOTS: [&str; 3] = ["Ring 3", "Graft 1", "Graft 2"];

impl Main {
    fn point_at_row(&mut self, k: usize, cx: &mut Context<Self>) {
        // the row the paperdoll pointed at: scroll it into view and light it up
        if let Some(pos) = self.items_child_of_row(k) {
            self.scroll("items").scroll_to_item(pos);
        }
        self.hl_row = Some((k, std::time::Instant::now()));
        cx.notify();
    }

    /// The items body's child index of row `k` (the body is one flat list).
    fn items_child_of_row(&self, k: usize) -> Option<usize> {
        let v = self.items.as_ref()?;
        let g = &v.groups;
        let mut i = usize::from(v.notice.is_some()) + usize::from(v.prices.can);
        let rares = v.prices.at.is_some() && g.gear.iter().chain(&g.flasks).chain(&g.jewels).any(|r| r.rarity != Rarity::Unique);
        i += usize::from(rares);
        let mut n = 0;
        for rows in [&g.gear, &g.flasks, &g.jewels] {
            i += 1; // the group's heading
            if k < n + rows.len() {
                return Some(i + (k - n));
            }
            i += rows.len().max(1);
            n += rows.len();
        }
        None
    }
}

fn paperdoll(m: &mut Main, all: &[Row], g: &poe_tracker_core::items::Groups, cx: &mut Context<Main>) -> Div {
    let index = |r: &Row| all.iter().position(|x| std::ptr::eq(x, r) || (x.slot == r.slot && x.title == r.title)).unwrap_or(0);
    let slot = |m: &mut Main, r: Option<&Row>, name: Option<&str>, w: f32, h: f32| -> AnyElement {
        m.tip_seq += 1;
        let d = div().id(("dslot", m.tip_seq as usize)).w(px(w)).h(px(h)).flex_none().rounded(px(3.)).child(item_pic(r, name.is_some()).size_full());
        match r {
            None => d.into_any_element(),
            Some(r) => {
                let k = index(r);
                let d = d.cursor_pointer().hover(|s| s.border_color(c(ALLOC))).on_click(cx.listener(move |m, _, _, cx| m.point_at_row(k, cx)));
                m.tooltip(d, Tip::Item(Box::new(RowTip::of(r)))).into_any_element()
            }
        }
    };
    let at = |rows: &[Row], name: &str| -> Option<usize> { rows.iter().position(|r| r.slots.iter().any(|s| s == name)) };
    let cell = 30.;
    let gap = 4.;
    let mut doll = panel(div()).p(px(10.)).relative().w(px(8. * cell + 7. * gap + 22.)).h(px(6. * cell + 5. * gap + 22.));
    for (name, (r0, c0, r1, c1)) in DOLL {
        let row = at(&g.gear, name).map(|i| &g.gear[i]);
        if OPTIONAL_SLOTS.contains(&name) && row.is_none() {
            continue;
        }
        let (x, y) = ((c0 - 1) as f32 * (cell + gap), (r0 - 1) as f32 * (cell + gap));
        let (w, h) = ((c1 - c0) as f32 * (cell + gap) - gap, (r1 - r0) as f32 * (cell + gap) - gap);
        let el = slot(m, row, Some(name), w, h);
        doll = doll.child(div().absolute().left(px(10. + x)).top(px(10. + y)).child(el));
    }
    let mut flasks = panel(div()).p(px(10.)).flex().flex_wrap().justify_center().gap(px(4.)).max_w(px(288.));
    for i in 1..=5 {
        let name = format!("Flask {i}");
        let row = at(&g.flasks, &name).map(|k| &g.flasks[k]);
        flasks = flasks.child(slot(m, row, Some(&name), 30., 60.));
    }
    let mut out = div().flex().flex_col().items_center().gap(px(10.)).child(doll).child(flasks);
    if !g.jewels.is_empty() {
        let mut jewels = panel(div()).p(px(10.)).flex().flex_wrap().justify_center().gap(px(4.)).max_w(px(288.));
        for r in &g.jewels {
            jewels = jewels.child(slot(m, Some(r), None, 30., 30.));
        }
        out = out.child(jewels);
    }
    out
}

fn irow(m: &mut Main, k: usize, r: &Row, prices: &PricesView, cx: &mut Context<Main>) -> AnyElement {
    let open = m.open_rows.contains(&k);
    let lit = m.hl_row.as_ref().is_some_and(|(i, _)| *i == k);
    let shown: Vec<_> = r.mods.iter().filter(|m| m.searched != Some(false)).collect();
    let gist = if r.rarity == Rarity::Unique {
        if r.mods.is_empty() {
            t("items.byName")
        } else {
            r.mods.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join(" · ")
        }
    } else {
        let mut s = shown.iter().take(3).map(|m| m.text.clone()).collect::<Vec<_>>().join(" · ");
        if shown.len() > 3 {
            s.push_str(&format!(" {}", tf("items.more", &[("count", &(shown.len() - 3))])));
        }
        s
    };
    let mut sub = r.subtitle.clone();
    if !r.flags.is_empty() {
        sub.push_str(&format!(" · {}", r.flags.join(", ")));
    }
    let title = div()
        .flex()
        .items_baseline()
        .min_w_0()
        .child(div().truncate().font_weight(FontWeight::BOLD).text_size(px(15.)).text_color(rarity_color(r.rarity)).child(r.title.clone()))
        .when(!r.notes.is_empty(), |d| {
            let badge = div().id(("hasnotes", k)).ml(px(8.)).px(px(6.)).border_1().border_color(c(LINE)).rounded(px(4.)).text_size(px(11.5)).text_color(c(DIM)).font_weight(FontWeight::SEMIBOLD).child(t("items.hasNotes"));
            d.child(m.hint(badge, t("items.hasNotesHint"), cx))
        });
    let it = div()
        .w(px(240.))
        .flex_shrink(1.)
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(c(DIM))
                .child(r.slot.clone())
                .when(r.copies > 1, |d| d.child(div().ml(px(6.)).px(px(6.)).border_1().border_color(c(LINE)).rounded(px(4.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ALLOC)).child(format!("×{}", r.copies)))),
        )
        .child(title)
        .child(div().text_size(px(13.)).text_color(c(DIM)).child(sub));
    let price = price_tag(m, r.price.as_ref(), prices, !r.mods.is_empty(), cx);
    let trade = r.trade.clone();
    let tb = small_button(("trade", k), format!("{} ↗", t("items.trade")), false).on_click(cx.listener(move |_, _, _, cx| {
        let _ = core::open_link(&trade);
        cx.stop_propagation();
    }));
    let tb = m.hint(tb, t(if r.rarity == Rarity::Unique { "items.tradeUnique" } else { "items.tradeBase" }), cx);
    let any = r.trade_any.clone().map(|u| {
        let b = small_button(("tradeAny", k), format!("{} ↗", t("items.anyBase")), false).text_color(c(DIM)).border_color(c(LINE)).on_click(cx.listener(move |_, _, _, cx| {
            let _ = core::open_link(&u);
            cx.stop_propagation();
        }));
        m.hint(b, t("items.anyBaseHint"), cx)
    });
    let summary = div()
        .id(("irow", k))
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(14.))
        .py(px(8.))
        .cursor_pointer()
        .when(open, |d| d.bg(c(SCENE2)))
        .when(lit, |d| d.bg(ca(ALLOC_BG)).border_1().border_color(c(ALLOC)))
        .hover(|s| s.bg(c(SCENE2)))
        .min_w_0()
        .child(item_pic(Some(r), false).size(px(48.)).flex_none())
        .child(it)
        .child(div().flex_1().min_w_0().truncate().text_color(c(IMOD)).text_size(px(14.)).child(gist))
        .child(div().flex_none().flex().gap(px(6.)).justify_end().items_center().children(price).child(tb).children(any))
        .on_click(cx.listener(move |m, _, _, cx| {
            if !m.open_rows.remove(&k) {
                m.open_rows.insert(k);
            }
            cx.notify();
        }));
    let mut row = div().w_full().min_w_0().border_t_1().border_color(c(PANEL_RULE)).child(summary);
    if open {
        let h4 = |s: String| div().mb(px(3.)).text_size(px(11.5)).font_weight(FontWeight::BOLD).text_color(c(DIM)).child(s.to_uppercase());
        let mut cols = div().pl(px(76.)).pr(px(14.)).pt(px(6.)).pb(px(14.)).flex().flex_wrap().gap_x(px(24.)).gap_y(px(8.));
        if !r.implicits.is_empty() {
            cols = cols.child(div().min_w(px(240.)).flex_1().child(h4(t("items.implicit"))).child(imods(&r.implicits)));
        }
        let head = t(if r.rarity == Rarity::Unique {
            if r.mods.is_empty() {
                "items.unique"
            } else {
                "items.pickedMods"
            }
        } else {
            "items.mods"
        });
        let mut mods = div().min_w(px(240.)).flex_1().child(h4(head));
        mods = if r.mods.is_empty() { mods.child(div().text_color(c(DIM)).text_size(px(13.)).child(t("items.nothingToChoose"))) } else { mods.child(imods(&r.mods)) };
        for x in &r.influences {
            mods = mods.child(div().text_size(px(13.)).text_color(c(DIM)).child(tf("items.influence", &[("name", x)])));
        }
        for f in &r.flags {
            mods = mods.child(div().text_size(px(13.)).text_color(c(REFUND)).child(f.clone()));
        }
        cols = cols.child(mods);
        if !r.notes.is_empty() {
            cols = cols.child(
                div()
                    .min_w(px(240.))
                    .flex_1()
                    .child(h4(t("items.notes")))
                    .child(div().px(px(12.)).py(px(8.)).border_1().border_color(c(EDGE)).bg(c(SCENE)).rounded(px(8.)).flex().flex_col().gap(px(4.)).children(r.notes.iter().map(|n| div().text_size(px(13.5)).line_height(px(19.5)).child(n.clone())))),
            );
        }
        row = row.child(cols);
    }
    row.into_any_element()
}

pub fn items(m: &mut Main, cx: &mut Context<Main>) -> AnyElement {
    let Some(v) = m.items.take() else { return empty_with_build_button(cx).into_any_element() };
    let out = items_of(m, &v, cx);
    m.items = Some(v);
    out
}

fn items_of(m: &mut Main, v: &poe_tracker_core::app::ItemsView, cx: &mut Context<Main>) -> AnyElement {
    let chosen = v.chosen.map(chosen_name).unwrap_or("none");
    let how = if chosen == "active" { tf("items.howActive", &[("spec", &v.spec)]) } else { tf(&format!("gems.how.{chosen}"), &[("spec", &v.spec)]) };
    let mut extra: Vec<AnyElement> = Vec::new();
    if !v.league.is_empty() {
        let l = div().id("league").text_size(px(13.)).text_color(c(DIM)).child(tf("items.tradeIn", &[("league", &v.league)]));
        extra.push(m.hint(l, t("items.leagueHint"), cx).into_any_element());
    }
    if !v.item_sets.is_empty() {
        extra.push(m.item_select.clone().into_any_element());
        extra.push(div().text_size(px(13.)).text_color(c(DIM)).child(how).into_any_element());
    }
    if chosen == "picked" {
        extra.push(small_button("followSpecItems", t("common.followSpec"), false).on_click(cx.listener(|m, _, _, _| drop(core::set_item_set(&m.shell, None)))).into_any_element());
    }
    let top = spec_bar(m, extra, cx);
    let g = &v.groups;
    let all: Vec<Row> = g.gear.iter().chain(&g.flasks).chain(&g.jewels).cloned().collect();
    let mut parts: Vec<AnyElement> = Vec::new();
    if let Some(n) = &v.notice {
        parts.push(div().text_color(c(DIM)).text_size(px(13.)).max_w(px(640.)).child(n.clone()).into_any_element());
    }
    let mut doll = None;
    if !v.item_sets.is_empty() {
        let priced: Vec<&Row> = all.iter().filter(|r| r.price.is_some()).collect();
        let count: usize = priced.iter().map(|r| r.copies).sum();
        let total: f64 = priced.iter().map(|r| r.price.as_ref().map_or(0., |p| p.chaos) * r.copies as f64).sum();
        parts.extend(price_bar(m, &v.prices, (tf("prices.uniques", &[("count", &count)]), total), cx));
        if v.prices.at.is_some() && all.iter().any(|r| r.rarity != Rarity::Unique) {
            parts.push(div().text_color(c(DIM)).text_size(px(13.)).max_w(px(640.)).child(t("prices.raresHint")).into_any_element());
        }
        let mut k = 0;
        for (title, rows, none) in [(t("items.gear"), &g.gear, t("items.noGear")), (t("items.flasks"), &g.flasks, t("items.noFlasks")), (t("items.jewels"), &g.jewels, tf("items.noJewels", &[("spec", &v.spec)]))] {
            parts.push(
                div()
                    .mt(px(if k == 0 { 0. } else { 16. }))
                    .border_1()
                    .border_b_0()
                    .rounded_t(px(4.))
                    .border_color(c(PANEL_EDGE))
                    .bg(panel_bg())
                    .px(px(14.))
                    .pt(px(8.))
                    .pb(px(7.))
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.))
                    .text_color(c(ALLOC))
                    .child(title)
                    .when(!rows.is_empty(), |d| d.child(div().font_family(BODY).font_weight(FontWeight::MEDIUM).text_size(px(12.5)).text_color(c(DIM)).child(rows.len().to_string())))
                    .into_any_element(),
            );
            let n = rows.len();
            if n == 0 {
                parts.push(div().border_1().border_t_0().rounded_b(px(4.)).border_color(c(PANEL_EDGE)).bg(panel_bg()).px(px(14.)).py(px(10.)).border_t_1().text_color(c(DIM)).child(none).into_any_element());
            }
            for (j, r) in rows.iter().enumerate() {
                let row = irow(m, k, r, &v.prices, cx);
                parts.push(div().w_full().min_w_0().overflow_hidden().border_l_1().border_r_1().border_color(c(PANEL_EDGE)).bg(panel_bg()).when(j + 1 == n, |d| d.border_b_1().rounded_b(px(4.))).child(row).into_any_element());
                k += 1;
            }
        }
        parts.push(div().mt(px(16.)).text_color(c(DIM)).text_size(px(13.)).max_w(px(640.)).child(rich(&t("items.help"), None)).into_any_element());
        doll = Some(paperdoll(m, &all, g, cx));
    }
    let body = div()
        .id("itemsbody")
        .flex_1()
        .overflow_y_scroll()
        .track_scroll(&m.scroll("items"))
        .px(px(20.))
        .pt(px(18.))
        .pb(px(32.))
        .min_w_0()
        .children(parts.into_iter().map(|p| div().w_full().max_w(px(1000.)).mx_auto().min_w_0().child(p)));
    let pane = div()
        .flex_1()
        .flex()
        .min_h_0()
        .min_w_0()
        .children(doll.map(|d| div().id("dollnav").flex_none().overflow_y_scroll().px(px(12.)).py(px(14.)).bg(c(0x0e0c09)).border_r_1().border_color(c(EDGE)).child(d)))
        .child(body);
    let _ = bar;
    div().flex_1().flex().flex_col().min_h_0().children(top).child(pane).into_any_element()
}
