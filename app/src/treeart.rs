// The passive tree in GGG's own art, for the Main window's Tree section only: drawn under the
// Mini-tree, which keeps the badges, Refund crosses, names and the mouse. Where things go comes
// from tree-art.json (scripts/extract_tree_art.py); the sprite sheets load from GGG's image
// server and are never bundled (PRODUCT.md). Until they load, or when they can't, the section
// draws the plain Mini-tree instead.
use crate::images;
use crate::minitree::Xf;
use crate::theme::*;
use gpui::{point, px, size, Bounds, Hsla, PathBuilder, Window};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Art {
    pub zoom: f32,
    pub sheets: HashMap<String, String>,
    /// [sheet, x, y, w, h]
    pub rects: Vec<(String, u32, u32, u32, u32)>,
    pub named: HashMap<String, usize>,
    /// id → [x, y, kind, lit icon, unlit icon]
    pub nodes: HashMap<u32, (f32, f32, String, i64, i64)>,
    /// [a, b] or [a, b, cx, cy, r, from, to] for an arc
    pub edges: Vec<Vec<f64>>,
    /// [x, y, rect, half]
    pub groups: Vec<(f32, f32, usize, u8)>,
    pub starts: HashMap<u32, String>,
    pub portraits: Portraits,
}

#[derive(Deserialize)]
pub struct Portraits {
    pub zoom: f32,
    pub sheets: HashMap<String, String>,
    pub rects: HashMap<String, (String, u32, u32, u32, u32)>,
}

pub fn art() -> &'static Art {
    static ART: OnceLock<Art> = OnceLock::new();
    ART.get_or_init(|| serde_json::from_str(include_str!("../assets/tree-art.json")).expect("bundled tree-art.json"))
}

/// Starts loading every sheet; true once all have loaded.
pub fn ready() -> bool {
    let a = art();
    let mut all = true;
    for url in a.sheets.values() {
        if images::source(url).is_none() {
            all = false;
        }
    }
    all
}

/// Whether a sheet failed: then the plain Mini-tree stays.
pub fn failed() -> bool {
    art().sheets.values().any(|u| images::failed(u))
}

// which frame a node wears: GGG's three, unallocated, can allocate, allocated
fn frames(kind: &str) -> Option<[&'static str; 3]> {
    Some(match kind {
        "s" => ["PSSkillFrame", "PSSkillFrameHighlighted", "PSSkillFrameActive"],
        "n" => ["NotableFrameUnallocated", "NotableFrameCanAllocate", "NotableFrameAllocated"],
        "k" => ["KeystoneFrameUnallocated", "KeystoneFrameCanAllocate", "KeystoneFrameAllocated"],
        "j" => ["JewelFrameUnallocated", "JewelFrameCanAllocate", "JewelFrameAllocated"],
        _ => return None,
    })
}

// a Mini-tree state as the game would show it: lit icon or not, and which frame
fn look(s: &str) -> (bool, usize) {
    match s {
        "alloc" | "refund" => (true, 2),
        "next" => (true, 1),
        "plan" => (false, 1),
        _ => (false, 0),
    }
}

fn taken(s: &str) -> bool {
    s == "alloc" || s == "refund"
}

fn sprite(w: &mut Window, a: &Art, r: usize, cx: f32, cy: f32, xf: Xf, flip: bool, dim: bool) {
    let Some((key, sx, sy, sw, sh)) = a.rects.get(r) else { return };
    let Some(url) = a.sheets.get(key) else { return };
    let Some(img) = images::sprite(url, (*sx, *sy, *sw, *sh), flip) else { return };
    let (ww, hh) = (*sw as f32 / a.zoom, *sh as f32 / a.zoom);
    let o = xf.pt(cx - ww / 2., cy - hh / 2.);
    let b = Bounds::new(o, size(px(xf.len(ww)), px(xf.len(hh))));
    let _ = w.paint_image(b, b, px(0.).into(), img, 0, false);
    // unchosen nodes sit back so the build reads first: a veil of the backdrop over them
    if dim {
        let _ = &b;
    }
}

/// Draws the tree for the frame, each node in its state from `states` (id → "alloc", "refund",
/// "next", "plan"; anything else is unchosen).
pub fn paint(xf: Xf, states: &HashMap<u32, &'static str>, w: &mut Window) {
    let a = art();
    let f = xf.f;
    let b = xf.b;
    let m = 400.; // world units past the frame's edge, so half-shown art still draws
    let (x0, y0, x1, y1) = (f.x0 - m, f.y0 - m, f.x0 + f.w + m, f.y0 + f.h + m);
    let inside = |x: f32, y: f32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    let state = |id: u32| states.get(&id).copied().unwrap_or("other");

    w.paint_quad(gpui::fill(b, c(SCENE)));
    // the stone backdrop, tiled at the sheet's scale
    if let Some(&bg) = a.named.get("Background2") {
        if let Some((key, sx, sy, sw, sh)) = a.rects.get(bg) {
            if let Some(img) = a.sheets.get(key).and_then(|u| images::sprite(u, (*sx, *sy, *sw, *sh), false)) {
                let (tw, th) = (*sw as f32 / a.zoom, *sh as f32 / a.zoom);
                let (ix0, iy0) = ((f.x0 / tw).floor() as i64, (f.y0 / th).floor() as i64);
                let (ix1, iy1) = (((f.x0 + f.w) / tw).ceil() as i64, ((f.y0 + f.h) / th).ceil() as i64);
                if (ix1 - ix0) * (iy1 - iy0) < 4000 {
                    w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| {
                        for ix in ix0..ix1 {
                            for iy in iy0..iy1 {
                                let o = xf.pt(ix as f32 * tw, iy as f32 * th);
                                let tb = Bounds::new(o, size(px(xf.len(tw) + 0.5), px(xf.len(th) + 0.5)));
                                let _ = w.paint_image(tb, tb, px(0.).into(), img.clone(), 0, false);
                            }
                        }
                    });
                }
            }
        }
    }
    w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| {
        // group backgrounds: a half image sits above its centre and is mirrored below it
        for (gx, gy, r, half) in &a.groups {
            if !inside(*gx, *gy) {
                continue;
            }
            if *half == 0 {
                sprite(w, a, *r, *gx, *gy, xf, false, false);
                continue;
            }
            let h = a.rects.get(*r).map_or(0., |r| r.4 as f32) / a.zoom;
            sprite(w, a, *r, *gx, *gy - h / 2., xf, false, false);
            sprite(w, a, *r, *gx, *gy + h / 2., xf, true, false);
        }
        // class starts: the Character's class shows its portrait, the rest the empty ring
        for (id, cls) in &a.starts {
            let Some((x, y, ..)) = a.nodes.get(id) else { continue };
            if !inside(*x, *y) {
                continue;
            }
            let name = if taken(state(*id)) { format!("center{}", cls.to_lowercase()) } else { "PSStartNodeBackgroundInactive".into() };
            if let Some(&r) = a.named.get(&name) {
                sprite(w, a, r, *x, *y, xf, false, false);
            }
        }
        // connections, coloured by what they mean for the build (as the plain Mini-tree does): taken in
        // gold, the way to the Next points in blue, later points dashed, Refunds dotted red
        let pens: [(&str, Hsla, f32, Option<[f32; 2]>); 5] = [
            ("other", c(0x4d4436), 9., None),
            ("plan", c(PLAN), 11., Some([34., 22.])),
            ("refund", c(REFUND), 14., Some([2., 26.])),
            ("next", c(NEXT), 14., None),
            ("alloc", c(ALLOC), 16., None),
        ];
        let mut by_pen: HashMap<&str, Vec<&Vec<f64>>> = HashMap::new();
        for e in &a.edges {
            let (ia, ib) = (e[0] as u32, e[1] as u32);
            let (Some(na), Some(nb)) = (a.nodes.get(&ia), a.nodes.get(&ib)) else { continue };
            if !inside(na.0, na.1) && !inside(nb.0, nb.1) {
                continue;
            }
            let (sa, sb) = (state(ia), state(ib));
            let s = if taken(sa) && taken(sb) {
                if sa == "refund" || sb == "refund" {
                    "refund"
                } else {
                    "alloc"
                }
            } else if sa != "other" && sb != "other" && (sa == "next" || sb == "next") {
                "next"
            } else if sa != "other" && sb != "other" {
                "plan"
            } else {
                "other"
            };
            by_pen.entry(s).or_default().push(e);
        }
        for (s, color, width, dash) in pens {
            let Some(list) = by_pen.get(s) else { continue };
            let px_w = xf.len(width).max(if s == "other" { 1. } else { 1.8 });
            let mut pb = PathBuilder::stroke(px(px_w));
            if let Some([on, off]) = dash {
                pb = pb.dash_array(&[px(xf.len(on).max(1.)), px(xf.len(off).max(1.))]);
            }
            for e in list {
                let na = &a.nodes[&(e[0] as u32)];
                let nb = &a.nodes[&(e[1] as u32)];
                pb.move_to(xf.pt(na.0, na.1));
                if e.len() < 7 {
                    pb.line_to(xf.pt(nb.0, nb.1));
                    continue;
                }
                let (ccx, ccy, r, ta, tb) = (e[2] as f32, e[3] as f32, e[4] as f32, e[5] as f32, e[6] as f32);
                let mut d = tb - ta;
                while d > std::f32::consts::PI {
                    d -= 2. * std::f32::consts::PI;
                }
                while d <= -std::f32::consts::PI {
                    d += 2. * std::f32::consts::PI;
                }
                let start = xf.pt(ccx + r * ta.cos(), ccy + r * ta.sin());
                let end = xf.pt(ccx + r * (ta + d).cos(), ccy + r * (ta + d).sin());
                pb.line_to(start);
                let rr = px(xf.len(r));
                pb.arc_to(point(rr, rr), px(0.), false, d > 0., end);
            }
            if let Ok(p) = pb.build() {
                w.paint_path(p, color);
            }
        }
        // nodes: icon, then its frame; unchosen ones sit back so the build reads first
        let veil = rgba_of(SCENE, 0.28);
        for (id, (x, y, kind, on, off)) in &a.nodes {
            if kind == "c" || !inside(*x, *y) {
                continue;
            }
            let (lit, frame) = look(state(*id));
            let icon = if lit { *on } else { *off };
            if icon >= 0 {
                sprite(w, a, icon as usize, *x, *y, xf, false, frame == 0);
            }
            if let Some(names) = frames(kind) {
                if let Some(&r) = a.named.get(names[frame]) {
                    sprite(w, a, r, *x, *y, xf, false, frame == 0);
                }
            }
            if frame == 0 {
                // a dark veil instead of the old page's 72% opacity
                let r = xf.len(if kind == "k" { 70. } else if kind == "n" { 52. } else { 32. });
                let at = xf.pt(*x, *y);
                w.paint_quad(gpui::quad(Bounds::new(point(at.x - px(r), at.y - px(r)), size(px(2. * r), px(2. * r))), px(r), veil, px(0.), veil, gpui::BorderStyle::Solid));
            }
        }
    });
}
