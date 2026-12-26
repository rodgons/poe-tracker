// The Mini-tree: draws a panel view and lets the mouse zoom and move it. Shared by the Corner
// panel and the Main window's Tree section, where GGG's own tree art (treeart.rs) is drawn
// underneath once its sprite sheets have loaded.
use crate::theme::*;
use gpui::{
    point, px, quad, size, App, BorderStyle, Bounds, FontWeight, Hsla, PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun,
    Window,
};
use poe_tracker_core::tree::{AscView, DrawnNode, PanelView};
use std::collections::{HashMap, HashSet};

fn radius(k: &str) -> f32 {
    match k {
        "notable" => 78.,
        "keystone" => 110.,
        "mastery" => 64.,
        "jewel" => 70.,
        "start" => 120.,
        _ => 46.,
    }
}

fn col(s: &str) -> Hsla {
    c(match s {
        "alloc" => ALLOC,
        "refund" => REFUND,
        "next" => NEXT,
        "plan" => PLAN,
        _ => OTHER,
    })
}

// zoom over the whole-spec view (1 = whole spec), centred on the next points; below 1 zooms out
// past the spec, down to the whole tree (`cam.min`, known once a frame is drawn)
pub const MAX_ZOOM: f32 = 6.;
pub const MIN_ZOOM: f32 = 0.05;

fn clamp_zoom(z: f32, min: f32) -> f32 {
    z.clamp(min, MAX_ZOOM)
}

/// The world box on screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub x0: f32,
    pub y0: f32,
    pub w: f32,
    pub h: f32,
}

impl Frame {
    pub fn cx(&self) -> f32 {
        self.x0 + self.w / 2.
    }
    pub fn cy(&self) -> f32 {
        self.y0 + self.h / 2.
    }
}

#[derive(Clone, Debug)]
pub struct Drag {
    pub x: f32,
    pub y: f32,
    pub cx: f32,
    pub cy: f32,
    pub scale: f32,
}

/// A camera: zoom, centre (None follows the Next points), the last drawn frame, and the lowest
/// zoom (the whole tree in view).
#[derive(Clone, Debug)]
pub struct Camera {
    pub zoom: f32,
    pub center: Option<(f32, f32)>,
    pub frame: Option<Frame>,
    pub drag: Option<Drag>,
    pub min: f32,
    /// where the last frame sat in the window, for the mouse
    pub screen: Option<Bounds<Pixels>>,
}

impl Camera {
    pub fn new(zoom: f32) -> Camera {
        Camera { zoom: clamp_zoom(if zoom > 0. { zoom } else { 1. }, MIN_ZOOM), center: None, frame: None, drag: None, min: MIN_ZOOM, screen: None }
    }
    pub fn reset(&mut self) {
        self.zoom = 1.;
        self.center = None;
    }
    /// The ⌥ keys: +1 in, -1 out, 0 whole spec.
    pub fn key(&mut self, step: i8) {
        if step == 0 {
            self.reset();
        } else {
            self.zoom = clamp_zoom(self.zoom * if step > 0 { 1.5 } else { 1. / 1.5 }, self.min);
        }
    }
    /// Pan moves a third of the view per press.
    pub fn pan(&mut self, dx: i8, dy: i8) {
        if let Some(f) = self.frame {
            self.center = Some((f.cx() + dx as f32 * f.w / 3., f.cy() + dy as f32 * f.h / 3.));
        }
    }
    /// The tree point under a window position, and where it sits in the view (0–1).
    fn under(&self, p: Point<Pixels>) -> Option<(f32, f32, f32, f32)> {
        let (f, b) = (self.frame?, self.screen?);
        let fx = (f32::from(p.x - b.origin.x)) / f32::from(b.size.width);
        let fy = (f32::from(p.y - b.origin.y)) / f32::from(b.size.height);
        Some((fx, fy, f.x0 + fx * f.w, f.y0 + fy * f.h))
    }
    /// A scroll: zooms around the pointer. Returns whether anything changed.
    pub fn wheel(&mut self, p: Point<Pixels>, dy: f32, lines: bool) -> bool {
        let Some((fx, fy, x, y)) = self.under(p) else { return false };
        let Some(f) = self.frame else { return false };
        let before = self.zoom;
        self.zoom = clamp_zoom(self.zoom * (-dy * if lines { 0.05 } else { 0.002 }).exp(), self.min);
        if self.zoom == before {
            return false;
        }
        // keep the point under the pointer still
        let w = f.w * before / self.zoom;
        let h = f.h * before / self.zoom;
        self.center = Some((x - fx * w + w / 2., y - fy * h + h / 2.));
        true
    }
    pub fn start_drag(&mut self, p: Point<Pixels>) {
        let (Some(f), Some(b)) = (self.frame, self.screen) else { return };
        self.drag = Some(Drag { x: p.x.into(), y: p.y.into(), cx: f.cx(), cy: f.cy(), scale: f.w / f32::from(b.size.width) });
    }
    pub fn drag_to(&mut self, p: Point<Pixels>) -> bool {
        let Some(d) = &self.drag else { return false };
        self.center = Some((d.cx - (f32::from(p.x) - d.x) * d.scale, d.cy - (f32::from(p.y) - d.y) * d.scale));
        true
    }
    pub fn end_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

/// The box around `nodes` padded by `pad`, grown to height = width × `ratio`.
fn fit<'a>(nodes: impl Iterator<Item = &'a DrawnNode> + Clone, pad: f32, ratio: f32) -> Frame {
    let xs = nodes.clone().map(|n| n.x as f32);
    let ys = nodes.map(|n| n.y as f32);
    let (mut x0, x1) = xs.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    let (mut y0, y1) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
    x0 -= pad;
    y0 -= pad;
    let mut w = x1 - x0 + pad;
    let mut h = y1 - y0 + pad;
    if h < w * ratio {
        y0 -= (w * ratio - h) / 2.;
        h = w * ratio;
    } else {
        x0 -= (h / ratio - w) / 2.;
        w = h / ratio;
    }
    Frame { x0, y0, w, h }
}

/// What to draw: a panel view, or the Ascendancy inset.
pub struct Tree<'a> {
    pub nodes: &'a [DrawnNode],
    pub edges: &'a [(u32, u32)],
    pub pending: &'a [u32],
}

impl<'a> Tree<'a> {
    pub fn of(v: &'a PanelView) -> Tree<'a> {
        Tree { nodes: &v.nodes, edges: &v.edges, pending: &v.pending }
    }
    pub fn asc(a: &'a AscView, pending: &'a [u32]) -> Tree<'a> {
        Tree { nodes: &a.nodes, edges: &a.edges, pending }
    }
}

#[derive(Clone, Copy)]
pub struct Opts {
    /// frames every node rather than the spec's
    pub all: bool,
    /// false draws the numbers without names
    pub names: bool,
    /// scales the nodes
    pub size: f32,
    /// leaves the paths and node bodies to the tree art drawn underneath: only the marks show
    pub art: bool,
    /// a zoomed view the mouse hasn't moved centres on Next point 1 alone
    pub lead: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { all: false, names: true, size: 1., art: false, lead: false }
    }
}

/// Works out the camera's frame for a view drawn into `width` × `height` px.
pub fn frame_for(t: &Tree, width: f32, height: f32, cam: &mut Camera, o: Opts) -> Option<Frame> {
    let ratio = height / width.max(1.);
    let mine: Vec<&DrawnNode> = if o.all { t.nodes.iter().collect() } else { t.nodes.iter().filter(|n| n.s != "other").collect() };
    // nothing to frame (an empty spec): an empty stage
    if mine.is_empty() {
        return None;
    }
    let pad = 160.;
    let Frame { mut x0, mut y0, mut w, mut h } = fit(mine.iter().copied(), pad, ratio);
    // the whole tree bounds the camera, so it can move to the sides the spec doesn't use
    let tree = if o.all { Frame { x0, y0, w, h } } else { fit(t.nodes.iter(), pad, ratio) };
    cam.min = (w / tree.w).min(1.);
    cam.zoom = clamp_zoom(cam.zoom, cam.min);
    if cam.zoom != 1. || cam.center.is_some() {
        let first: Vec<&DrawnNode> = if cam.zoom > 1. && o.lead { t.nodes.iter().filter(|n| n.i == 1).take(1).collect() } else { Vec::new() };
        let next: Vec<&DrawnNode> = if cam.zoom > 1. { t.nodes.iter().filter(|n| n.s == "next").collect() } else { Vec::new() };
        let focus = if !first.is_empty() { first } else { next };
        let (cx, cy) = cam.center.unwrap_or_else(|| {
            if focus.is_empty() {
                (x0 + w / 2., y0 + h / 2.)
            } else {
                let n = focus.len() as f32;
                (focus.iter().map(|n| n.x as f32).sum::<f32>() / n, focus.iter().map(|n| n.y as f32).sum::<f32>() / n)
            }
        });
        let (zw, zh) = (w / cam.zoom, h / cam.zoom);
        // stay inside the whole-tree frame (centred on it when the view is wider than the tree)
        let keep = |c: f32, z: f32, t0: f32, t: f32| if z >= t { t0 + (t - z) / 2. } else { (c - z / 2.).clamp(t0, t0 + t - z) };
        x0 = keep(cx, zw, tree.x0, tree.w);
        y0 = keep(cy, zh, tree.y0, tree.h);
        w = zw;
        h = zh;
        if cam.center.is_some() {
            cam.center = Some((x0 + w / 2., y0 + h / 2.));
        }
    }
    let f = Frame { x0, y0, w, h };
    cam.frame = Some(f);
    Some(f)
}

/// World to window pixels for one drawn frame.
#[derive(Clone, Copy)]
pub struct Xf {
    pub f: Frame,
    pub b: Bounds<Pixels>,
    /// world units per px
    pub u: f32,
}

impl Xf {
    pub fn new(f: Frame, b: Bounds<Pixels>) -> Xf {
        Xf { f, b, u: f.w / f32::from(b.size.width).max(1.) }
    }
    pub fn pt(&self, x: f32, y: f32) -> Point<Pixels> {
        point(self.b.origin.x + px((x - self.f.x0) / self.u), self.b.origin.y + px((y - self.f.y0) / self.u))
    }
    pub fn len(&self, d: f32) -> f32 {
        d / self.u
    }
}

fn circle(w: &mut Window, at: Point<Pixels>, r: f32, fill: impl Into<gpui::Background>, border: f32, border_color: Hsla) {
    let b = Bounds::new(point(at.x - px(r), at.y - px(r)), size(px(2. * r), px(2. * r)));
    w.paint_quad(quad(b, px(r), fill, px(border), border_color, BorderStyle::Solid));
}

fn diamond(w: &mut Window, at: Point<Pixels>, r: f32, fill: Option<Hsla>, stroke: Option<(f32, Hsla)>) {
    // a square of half-side r turned 45°: its corners r·√2 from the centre
    let d = r * std::f32::consts::SQRT_2;
    let pts = [(0., -d), (d, 0.), (0., d), (-d, 0.)];
    let mk = |mut b: PathBuilder| {
        b.move_to(point(at.x + px(pts[0].0), at.y + px(pts[0].1)));
        for p in &pts[1..] {
            b.line_to(point(at.x + px(p.0), at.y + px(p.1)));
        }
        b.close();
        b.build().ok()
    };
    if let Some(color) = fill {
        if let Some(p) = mk(PathBuilder::fill()) {
            w.paint_path(p, color);
        }
    }
    if let Some((width, color)) = stroke {
        if let Some(p) = mk(PathBuilder::stroke(px(width))) {
            w.paint_path(p, color);
        }
    }
}

fn line(w: &mut Window, a: Point<Pixels>, b: Point<Pixels>, width: f32, color: Hsla, dash: Option<[f32; 2]>) {
    let mut pb = PathBuilder::stroke(px(width));
    if let Some([on, off]) = dash {
        pb = pb.dash_array(&[px(on), px(off)]);
    }
    pb.move_to(a);
    pb.line_to(b);
    if let Ok(p) = pb.build() {
        w.paint_path(p, color);
    }
}

/// A Refund's cross: hue-independent, so it never reads as a taken point.
fn cross(w: &mut Window, at: Point<Pixels>, s: f32) {
    let red = c(REFUND);
    line(w, point(at.x - px(s), at.y - px(s)), point(at.x + px(s), at.y + px(s)), 1.8, red, None);
    line(w, point(at.x + px(s), at.y - px(s)), point(at.x - px(s), at.y + px(s)), 1.8, red, None);
}

/// A Pending refund's counter-clockwise "undo" arrow around the node, open at the top.
fn undo(w: &mut Window, at: Point<Pixels>, r: f32) {
    let a0 = -std::f32::consts::PI / 3.;
    let a1 = a0 - 1.65 * std::f32::consts::PI;
    let p = |a: f32| point(at.x + px(r * a.cos()), at.y + px(r * a.sin()));
    let mut pb = PathBuilder::stroke(px(1.4));
    pb.move_to(p(a0));
    // counter-clockwise in steps (an SVG arc of more than half a turn)
    let steps = 24;
    for k in 1..=steps {
        pb.line_to(p(a0 + (a1 - a0) * k as f32 / steps as f32));
    }
    if let Ok(path) = pb.build() {
        w.paint_path(path, c(INK));
    }
    let (ex, ey) = (f32::from(at.x) + r * a1.cos(), f32::from(at.y) + r * a1.sin());
    let (tx, ty) = (a1.sin(), -a1.cos());
    let h = 2.6;
    let mut pb = PathBuilder::fill();
    pb.move_to(point(px(ex + tx * h), px(ey + ty * h)));
    pb.line_to(point(px(ex - ty * h * 0.8), px(ey + tx * h * 0.8)));
    pb.line_to(point(px(ex + ty * h * 0.8), px(ey - tx * h * 0.8)));
    pb.close();
    if let Ok(path) = pb.build() {
        w.paint_path(path, c(INK));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn text(w: &mut Window, cx: &mut App, s: &str, at: Point<Pixels>, size_px: f32, color: Hsla, weight: FontWeight, family: &'static str, halo: Option<(Hsla, f32)>, align: TextAlign) {
    let font = gpui::Font { family: family.into(), weight, ..gpui::font(family) };
    let mk = |color: Hsla| TextRun { len: s.len(), font: font.clone(), color, background_color: None, underline: None, strikethrough: None };
    let shaped = w.text_system().shape_line(SharedString::from(s.to_string()), px(size_px), &[mk(color)], None);
    let width = shaped.width();
    let x = match align {
        TextAlign::Center => at.x - width / 2.,
        TextAlign::Right => at.x - width,
        _ => at.x,
    };
    // `at` is the baseline, as in SVG
    let top = at.y - px(size_px * 0.8);
    let lh = px(size_px);
    if let Some((hc, hw)) = halo {
        let halo = w.text_system().shape_line(SharedString::from(s.to_string()), px(size_px), &[mk(hc)], None);
        let r = hw / 2.;
        for (dx, dy) in [(-r, 0.), (r, 0.), (0., -r), (0., r), (-r * 0.7, -r * 0.7), (r * 0.7, -r * 0.7), (-r * 0.7, r * 0.7), (r * 0.7, r * 0.7)] {
            let _ = halo.paint(point(x + px(dx), top + px(dy)), lh, TextAlign::Left, None, w, cx);
        }
    }
    let _ = shaped.paint(point(x, top), lh, TextAlign::Left, None, w, cx);
}

fn text_width(s: &str, size_px: f32) -> f32 {
    s.chars().count() as f32 * size_px * 0.58
}

struct NextMark {
    id: u32,
    i: usize,
    x: f32,
    y: f32,
    r: f32,
    name: String,
    b: (f32, f32, f32),
}

/// Badge discs where they ended up, for the mouse: (node id, centre, radius) in px.
pub type Hits = Vec<(u32, Point<Pixels>, f32)>;

/// Paints view `t` into bounds `b` with the camera's frame. Returns what the mouse can point
/// at: every node and badge, in window pixels.
pub fn paint(t: &Tree, xf: Xf, o: Opts, w: &mut Window, cx: &mut App) -> Hits {
    let by: HashMap<u32, &DrawnNode> = t.nodes.iter().map(|n| (n.id, n)).collect();
    let u = xf.u;
    let mut hits = Hits::new();
    let pending: HashSet<u32> = t.pending.iter().copied().collect();
    if !o.art {
        for (a, b) in t.edges {
            let (Some(a), Some(b)) = (by.get(a), by.get(b)) else { continue };
            let taken = |n: &DrawnNode| n.s == "alloc" || n.s == "refund";
            let s = if taken(a) && taken(b) {
                if a.s == "refund" || b.s == "refund" {
                    "refund"
                } else {
                    "alloc"
                }
            } else if a.s != "other" && b.s != "other" && (a.s == "next" || b.s == "next") {
                "next"
            } else if a.s != "other" && b.s != "other" {
                "plan"
            } else {
                "other"
            };
            // later paths are dashed, refund paths dotted: neither depends on hue
            let dash = match s {
                "plan" => Some([4., 3.]),
                "refund" => Some([1., 4.]),
                _ => None,
            };
            let width = match s {
                "other" => 1.,
                "plan" => 1.4,
                _ => 2.4,
            };
            line(w, xf.pt(a.x as f32, a.y as f32), xf.pt(b.x as f32, b.y as f32), width, col(s), dash);
        }
    }
    let mut next = Vec::new();
    let mut names: Vec<(u8, &DrawnNode, f32)> = Vec::new();
    for n in t.nodes {
        let r = radius(n.k) * o.size * if n.s == "other" { 0.7 } else { 1. } / u;
        let at = xf.pt(n.x as f32, n.y as f32);
        hits.push((n.id, at, r.max(5.)));
        if o.art {
            // over the art only a Next point is ringed (its frame alone reads as "can allocate")
            if n.s == "next" {
                let ring = r * 1.15;
                let width = (2.2f32).max(12. / u);
                if n.k == "mastery" {
                    diamond(w, at, ring, None, Some((width, c(NEXT))));
                } else {
                    circle(w, at, ring, gpui::transparent_black(), width, c(NEXT));
                }
            }
        } else {
            // taken points are solid; Next points and Refunds are hollow, told apart by the badge and the cross
            let fill = match n.s {
                "alloc" => c(ALLOC),
                "next" | "refund" => c(SCENE),
                _ => c(SCENE2),
            };
            let bw = if n.s == "next" { 2.4 } else { 1.4 };
            if n.k == "mastery" {
                diamond(w, at, r, Some(fill), Some((bw, col(n.s))));
            } else {
                circle(w, at, r, fill, bw, col(n.s));
            }
        }
        // the marks keep a minimum on-screen size, so they read even when the whole spec shrinks nodes to dots
        if n.s == "refund" {
            cross(w, at, r.max(4.5) * 0.75);
        }
        if pending.contains(&n.id) {
            undo(w, at, (r + 4.).max(8.));
        }
        if n.i > 0 {
            next.push(NextMark { id: n.id, i: n.i, x: f32::from(at.x), y: f32::from(at.y), r, name: n.n.split(" → ").next().unwrap_or("").to_string(), b: (0., 0., 0.) });
            continue;
        }
        let named = n.s == "refund" || (n.k != "small" && n.k != "start" && n.k != "mastery" && n.s != "other");
        if named {
            let rank = if n.s == "refund" {
                0
            } else if n.k == "keystone" {
                1
            } else if n.s == "alloc" {
                2
            } else {
                3
            };
            names.push((rank, n, r));
        }
    }
    marks(&mut next, if o.names { names } else { Vec::new() }, xf, o.names, w, cx, &mut hits);
    hits
}

type Box4 = (f32, f32, f32, f32);

fn overlaps(a: Box4, b: Box4) -> bool {
    !(a.1 < b.0 || a.0 > b.1 || a.3 < b.2 || a.2 > b.3)
}

/// The Next points' numbered badges, then every name. Badges are placed in order, so 1 always keeps
/// its spot on its node; a later badge that would cover an earlier one moves beside its node on a short
/// leader line. Names go next to their node only where they fit inside the frame without covering a badge
/// or another name: Next points' first, then Refunds, keystones, taken and later points. A name with no
/// room is left out (a Next point still shows its number). Badges are drawn last-to-first so 1 is on top.
fn marks(next: &mut [NextMark], mut names: Vec<(u8, &DrawnNode, f32)>, xf: Xf, named: bool, w: &mut Window, cx: &mut App, hits: &mut Hits) {
    next.sort_by_key(|p| p.i);
    let b = xf.b;
    let (fx0, fx1) = (f32::from(b.origin.x) + 2., f32::from(b.origin.x + b.size.width) - 2.);
    let (fy0, fy1) = (f32::from(b.origin.y) + 2., f32::from(b.origin.y + b.size.height) - 2.);
    let mut discs: Vec<(f32, f32, f32)> = Vec::new();
    let mut boxes: Vec<Box4> = Vec::new();
    let disc = |d: (f32, f32, f32)| (d.0 - d.2, d.0 + d.2, d.1 - d.2, d.1 + d.2);
    #[allow(clippy::needless_range_loop)]
    for i in 0..next.len() {
        let p = &next[i];
        let br = if p.i == 1 { 11. } else { 8.5 };
        let clear = |x: f32, y: f32, discs: &Vec<(f32, f32, f32)>, boxes: &Vec<Box4>| {
            discs.iter().all(|d| ((d.0 - x).powi(2) + (d.1 - y).powi(2)).sqrt() >= d.2 + br + 1.) && boxes.iter().all(|bx| !overlaps(disc((x, y, br)), *bx))
        };
        let mut at = (p.x, p.y, br);
        if !clear(p.x, p.y, &discs, &boxes) {
            let d = p.r + br + 6.;
            'search: for k in [1., 1.8, 2.6] {
                for j in 0..8 {
                    let a = -std::f32::consts::FRAC_PI_4 - j as f32 * std::f32::consts::FRAC_PI_4;
                    let (x, y) = (p.x + a.cos() * d * k, p.y + a.sin() * d * k);
                    if clear(x, y, &discs, &boxes) {
                        at = (x, y, br);
                        break 'search;
                    }
                }
            }
        }
        next[i].b = at;
        discs.push(at);
    }
    // names at 11px with a dark halo, so they read over paths and the game behind a panel
    let fs = 11.;
    let place = |name: &str, d: (f32, f32, f32), gap: f32, boxes: &mut Vec<Box4>| -> Option<(f32, f32, TextAlign)> {
        let tw = text_width(name, fs);
        let spots = [
            (d.0, d.1 - d.2 - gap, TextAlign::Center),
            (d.0, d.1 + d.2 + gap + fs * 0.8, TextAlign::Center),
            (d.0 + d.2 + gap, d.1 + fs * 0.35, TextAlign::Left),
            (d.0 - d.2 - gap, d.1 + fs * 0.35, TextAlign::Right),
        ];
        for (x, y, anchor) in spots {
            let x0 = match anchor {
                TextAlign::Center => x - tw / 2.,
                TextAlign::Left => x,
                _ => x - tw,
            };
            let bx = (x0, x0 + tw, y - fs * 0.8, y + fs * 0.2);
            if bx.0 < fx0 || bx.1 > fx1 || bx.2 < fy0 || bx.3 > fy1 {
                continue;
            }
            if discs.iter().any(|o| overlaps(disc(*o), bx)) || boxes.iter().any(|o| overlaps(*o, bx)) {
                continue;
            }
            boxes.push(bx);
            return Some((x, y, anchor));
        }
        None
    };
    let mut next_names = Vec::new();
    if named {
        for p in next.iter() {
            if let Some(at) = place(&p.name, p.b, 3., &mut boxes) {
                next_names.push((p.name.clone(), at));
            }
        }
    }
    names.sort_by_key(|(rank, _, _)| *rank);
    let mut other_names = Vec::new();
    for (_, n, r) in &names {
        let at = xf.pt(n.x as f32, n.y as f32);
        let name = n.n.split(" → ").next().unwrap_or("").to_string();
        if let Some(spot) = place(&name, (f32::from(at.x), f32::from(at.y), *r), 5., &mut boxes) {
            let color = match n.s {
                "refund" => c(REFUND),
                "alloc" => c(ALLOC),
                _ => c(DIM),
            };
            other_names.push((name, spot, color));
        }
    }
    let scene = c(SCENE);
    for (name, (x, y, a), color) in other_names {
        text(w, cx, &name, point(px(x), px(y)), fs, color, FontWeight::NORMAL, BODY, Some((scene, 2.5)), a);
    }
    for p in next.iter().rev() {
        let (bx, by, br) = p.b;
        if bx != p.x || by != p.y {
            let d = ((bx - p.x).powi(2) + (by - p.y).powi(2)).sqrt().max(0.01);
            let (ux, uy) = ((bx - p.x) / d, (by - p.y) / d);
            line(w, point(px(p.x + ux * p.r), px(p.y + uy * p.r)), point(px(bx - ux * br), px(by - uy * br)), 1.2, c(NEXT), None);
        }
    }
    for p in next.iter().rev() {
        let (bx, by, br) = p.b;
        let lead = p.i == 1;
        circle(w, point(px(bx), px(by)), br, c(NEXT), if lead { 1.5 } else { 0. }, c(INK));
        let bfs = if lead { 12. } else { 10. };
        text(w, cx, &p.i.to_string(), point(px(bx), px(by + bfs * 0.36)), bfs, c(SCENE), FontWeight::SEMIBOLD, MONO, None, TextAlign::Center);
        hits.push((p.id, point(px(bx), px(by)), br));
    }
    for (name, (x, y, a)) in next_names {
        text(w, cx, &name, point(px(x), px(y)), fs, c(NEXT), FontWeight::SEMIBOLD, BODY, Some((scene, 3.)), a);
    }
}

/// The node under the pointer: the closest hit within its radius, badges first (drawn last).
pub fn hit(hits: &Hits, p: Point<Pixels>) -> Option<u32> {
    let (x, y) = (f32::from(p.x), f32::from(p.y));
    hits.iter()
        .rev()
        .filter(|(_, at, r)| ((f32::from(at.x) - x).powi(2) + (f32::from(at.y) - y).powi(2)).sqrt() <= *r + 2.)
        .min_by(|a, b| {
            let d = |h: &(u32, Point<Pixels>, f32)| (f32::from(h.1.x) - x).powi(2) + (f32::from(h.1.y) - y).powi(2);
            d(a).total_cmp(&d(b))
        })
        .map(|h| h.0)
}

/// A 14px legend mark, drawn with the same shapes as the tree: "taken", "next", "refund", "pending", "later".
pub fn swatch(kind: &str, at: Point<Pixels>, w: &mut Window, cx: &mut App) {
    let p = |x: f32, y: f32| point(at.x + px(x), at.y + px(y));
    match kind {
        "taken" => circle(w, p(7., 7.), 4., c(ALLOC), 0., c(ALLOC)),
        "next" => {
            circle(w, p(7., 7.), 6.5, c(NEXT), 0., c(NEXT));
            text(w, cx, "1", p(7., 10.), 9., c(SCENE), FontWeight::SEMIBOLD, MONO, None, TextAlign::Center);
        }
        "refund" => {
            circle(w, p(7., 7.), 4., c(SCENE), 1.2, c(REFUND));
            cross(w, p(7., 7.), 3.4);
        }
        "pending" => {
            circle(w, p(7., 7.), 2.5, c(ALLOC), 0., c(ALLOC));
            undo(w, p(7., 7.), 5.2);
        }
        _ => line(w, p(1., 7.), p(13., 7.), 1.6, c(PLAN), Some([3., 2.])),
    }
}
