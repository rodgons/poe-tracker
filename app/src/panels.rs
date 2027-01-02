// The in-game panels: the Corner panel (the whole tree spec, the Next points numbered), the Gem
// panel (only what needs doing to make the socketed gems match the Skill set) and the Guide
// panel (the Leveling guide's current step, in a strip above the skill bar). Each is a pop-up
// window that floats over the game, takes the mouse (scroll to zoom, drag to move) but never
// the keyboard, and hides when the game isn't in front.
use crate::guide_parts as gp;
use crate::icons::{icon, Icon};
use crate::minitree::{self, Camera, Opts, Tree, Xf};
use crate::native;
use crate::prefs;
use crate::settings_sec::key_label;
use crate::shell::Shell;
use crate::text::{ago, rich, t, tf};
use crate::theme::*;
use gpui::{
    canvas, div, prelude::*, px, size, AnyElement, App, Bounds, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollEvent, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};
use poe_tracker_core::app::{self as core, GemsView, GuideView};
use poe_tracker_core::gems::Status;
use poe_tracker_core::tree::PanelView;
use poe_tracker_core::{gamewin, locks::Locked, placement, store};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    Corner,
    Gems,
    Guide,
}

impl Which {
    pub const ALL: [Which; 3] = [Which::Corner, Which::Gems, Which::Guide];
    fn index(self) -> usize {
        self as usize
    }
    fn width(self) -> f32 {
        match self {
            Which::Corner => 436.,
            Which::Gems => 276.,
            Which::Guide => 560.,
        }
    }
    fn height(self) -> f32 {
        match self {
            Which::Corner => 520.,
            Which::Gems => 300.,
            Which::Guide => 200.,
        }
    }
}

/// The panel windows (made when a panel first shows, kept after) and which show.
#[derive(Default)]
pub struct Panels {
    windows: [Option<WindowHandle<Panel>>; 3],
    pub shown: [bool; 3],
}

impl gpui::Global for Panels {}

pub struct Panel {
    which: Which,
    shell: Shell,
    plan: Option<PanelView>,
    gems: Option<GemsView>,
    guide: Option<GuideView>,
    cam: Rc<RefCell<Camera>>,
    hits: Rc<RefCell<minitree::Hits>>,
    /// a new Next point 1 (a point was just taken): a zoomed view moves to it, even after a drag
    leading: Option<u32>,
    /// where in the window the title was grabbed, while dragging the panel
    grab: Option<Point<Pixels>>,
    fitted: Rc<Cell<f32>>,
    hotkey: String,
    permission: String,
    fresh: bool,
    hovered: bool,
    copied: Option<(String, std::time::Instant)>,
    asc_min: bool,
    _tick: Option<gpui::Task<()>>,
}

impl Panel {
    fn new(which: Which, shell: Shell, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = prefs::get();
        let mut panel = Panel {
            which,
            shell,
            plan: None,
            gems: None,
            guide: None,
            cam: Rc::new(RefCell::new(Camera::new(p.zoom))),
            hits: Default::default(),
            leading: None,
            grab: None,
            fitted: Rc::new(Cell::new(0.)),
            hotkey: String::new(),
            permission: crate::platform::permission().to_string(),
            // the controls hint stays up for the first few launches
            fresh: p.runs <= 3,
            hovered: false,
            copied: None,
            asc_min: p.asc_min,
            _tick: None,
        };
        panel.reload(cx);
        // the play clock and "as of" count on
        panel._tick = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
            let Ok(()) = this.update(cx, |p, cx| p.tick(cx)) else { return };
        }));
        panel
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.copied.as_ref().is_some_and(|(_, at)| at.elapsed().as_millis() > 1400) {
            self.copied = None;
            cx.notify();
        }
        let counting = match self.which {
            Which::Guide => self.guide.as_ref().and_then(|g| g.timer.as_ref()).is_some_and(|t| t.since.is_some()),
            Which::Gems => core::now_secs() % 30 == 0 && self.gems.as_ref().is_some_and(|g| g.as_of.is_some()),
            Which::Corner => false,
        };
        if counting {
            cx.notify();
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let st = self.shell.state.locked();
        let binds = poe_tracker_core::keys::current();
        match self.which {
            Which::Corner => {
                let v = core::panel_view_of(&st);
                drop(st);
                self.set_plan(v);
                self.hotkey = key_label(&binds.toggle);
            }
            Which::Gems => {
                self.gems = core::gems_view_of(&st);
                self.hotkey = key_label(&binds.gem_toggle);
            }
            Which::Guide => {
                self.guide = Some(core::guide_view_of(&st, true));
                self.hotkey = key_label(&binds.guide_toggle);
            }
        }
        cx.notify();
    }

    pub fn set_plan(&mut self, v: Option<PanelView>) {
        let first = v.as_ref().and_then(|v| v.nodes.iter().find(|n| n.i == 1)).map(|n| n.id);
        if first != self.leading {
            self.leading = first;
            self.cam.borrow_mut().center = None;
        }
        self.plan = v;
    }

    pub fn zoom(&mut self, step: i8, cx: &mut Context<Self>) {
        self.cam.borrow_mut().key(step);
        let z = self.cam.borrow().zoom;
        prefs::update(|p| p.zoom = z);
        cx.notify();
    }

    pub fn pan(&mut self, dx: i8, dy: i8, cx: &mut Context<Self>) {
        self.cam.borrow_mut().pan(dx, dy);
        cx.notify();
    }

    pub fn set_permission(&mut self, p: String, cx: &mut Context<Self>) {
        if p != self.permission {
            self.permission = p;
            cx.notify();
        }
    }

    // ---- dragging the panel by its title ----

    fn drag_start(&mut self, e: &MouseDownEvent, window: &mut Window, _: &mut Context<Self>) {
        self.grab = Some(e.position);
        let o = window.bounds().origin;
        self.shell.state.locked().drag_from = Some((f32::from(o.x) as f64, f32::from(o.y) as f64));
    }

    fn drag_move(&mut self, e: &MouseMoveEvent, window: &mut Window, _: &mut Context<Self>) {
        let Some(grab) = self.grab else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            return self.drag_end(window);
        }
        let o = window.bounds().origin;
        let at = (f32::from(o.x + e.position.x - grab.x) as f64, f32::from(o.y + e.position.y - grab.y) as f64);
        let at = self.clamped(at, window);
        native::move_to(window, at.0, at.1);
    }

    /// Inside the game window, when it's known.
    fn clamped(&self, at: (f64, f64), window: &Window) -> (f64, f64) {
        let frame = self.shell.state.locked().frame.map(|f| logical(f, window));
        let size = logical_size(window);
        match frame {
            Some(f) => placement::place(f, size, Some(placement::spot_of(f, size, at))),
            None => at,
        }
    }

    fn drag_end(&mut self, window: &mut Window) {
        if self.grab.take().is_none() {
            return;
        }
        let o = window.bounds().origin;
        let at = (f32::from(o.x) as f64, f32::from(o.y) as f64);
        let size = logical_size(window);
        let mut st = self.shell.state.locked();
        st.drag_from = None;
        // dropping it remembers the spot within the game window
        if let Some(f) = st.frame.map(|f| logical(f, window)) {
            let spot = Some(placement::spot_of(f, size, at));
            match self.which {
                Which::Gems => st.saved.gem_spot = spot,
                Which::Guide => st.saved.guide_spot = spot,
                Which::Corner => st.saved.panel_spot = spot,
            }
            let _ = store::save(&st.path, &st.saved);
        }
    }

    fn draggable(&self, d: gpui::Stateful<Div>, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        d.cursor_move().on_mouse_down(MouseButton::Left, cx.listener(|p, e: &MouseDownEvent, w, cx| p.drag_start(e, w, cx)))
    }

    fn copy(&mut self, text: &str, cx: &mut Context<Self>) {
        // the panel never takes focus, so the app writes the clipboard for it
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        self.copied = Some((text.to_string(), std::time::Instant::now()));
        cx.notify();
    }
}

fn logical(f: gamewin::Frame, window: &Window) -> gamewin::Frame {
    let s = if gamewin::LOGICAL { 1. } else { native::scale(window) };
    gamewin::Frame { x: f.x / s, y: f.y / s, w: f.w / s, h: f.h / s }
}

fn logical_size(window: &Window) -> (f64, f64) {
    let b = window.bounds().size;
    (f32::from(b.width) as f64, f32::from(b.height) as f64)
}

/// Puts a panel inside the game window at the player's spot (by default the Corner panel
/// top-right, the Gem panel beside the gem level-up icons, the Guide panel above the skill bar),
/// or in the screen corner when the game window can't be found.
fn position(which: Which, shell: &Shell, window: &mut Window, cx: &App) {
    let (frame, spot, dragging) = {
        let st = shell.state.locked();
        let spot = match which {
            Which::Gems => st.saved.gem_spot,
            Which::Guide => st.saved.guide_spot,
            Which::Corner => st.saved.panel_spot,
        };
        (st.frame, spot, st.drag_from.is_some())
    };
    if dragging {
        return;
    }
    let size = logical_size(window);
    let (x, y) = match frame.map(|f| logical(f, window)) {
        None => {
            // the screen corner, 16px in
            let Some(d) = window.display(cx) else { return };
            let b = d.bounds();
            (f32::from(b.origin.x + b.size.width) as f64 - size.0 - 16., f32::from(b.origin.y) as f64 + 16.)
        }
        Some(f) => match (spot, which) {
            (None, Which::Gems) => placement::beside_gem_icons(f, size),
            (None, Which::Guide) => placement::above_skill_bar(f, size),
            _ => placement::place(f, size, spot),
        },
    };
    native::move_to(window, x, y);
}

fn open(which: Which, shell: &Shell, cx: &mut App) -> gpui::Task<anyhow::Result<WindowHandle<Panel>>> {
    let (w, h) = (which.width(), which.height());
    let display = cx.primary_display();
    let origin = display.as_ref().map(|d| {
        let b = d.bounds();
        gpui::point(b.origin.x + b.size.width - px(w + 16.), b.origin.y + px(16.))
    });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin: origin.unwrap_or_default(), size: size(px(w), px(h)) })),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some(crate::platform::IDENTIFIER.into()),
        ..Default::default()
    };
    let shell = shell.clone();
    cx.open_window(options, move |window, cx| {
        native::panel(window);
        cx.new(|cx| Panel::new(which, shell, window, cx))
    })
}

/// Shows or hides each panel as the toggle loop says.
pub fn set_shown(shown: [bool; 3], shell: &Shell, cx: &mut App) {
    if !cx.has_global::<Panels>() {
        cx.set_global(Panels::default());
    }
    for which in Which::ALL {
        let i = which.index();
        let on = shown[i];
        let was = cx.global::<Panels>().shown[i];
        cx.global_mut::<Panels>().shown[i] = on;
        let handle = cx.global::<Panels>().windows[i];
        match (on, handle) {
            (true, Some(h)) => {
                let s = shell.clone();
                let ok = h
                    .update(cx, |p, window, cx| {
                        p.reload(cx);
                        position(which, &s, window, cx);
                        native::show(window);
                    })
                    .is_ok();
                if !ok {
                    cx.global_mut::<Panels>().windows[i] = None;
                    open_and_show(which, shell, cx);
                }
            }
            (true, None) => open_and_show(which, shell, cx),
            (false, Some(h)) if was => {
                let _ = h.update(cx, |p, window, _| {
                    p.grab = None;
                    native::hide(window);
                });
            }
            _ => {}
        }
    }
}

fn open_and_show(which: Which, shell: &Shell, cx: &mut App) {
    let shell2 = shell.clone();
    let task = open(which, shell, cx);
    let opts = cx.spawn(async move |cx| {
        let Ok(h) = task.await else { return };
        cx.update(|cx| {
            cx.global_mut::<Panels>().windows[which.index()] = Some(h);
            let still = cx.global::<Panels>().shown[which.index()];
            let s = shell2.clone();
            let _ = h.update(cx, |_, window, cx| {
                position(which, &s, window, cx);
                if still {
                    native::show(window);
                } else {
                    native::hide(window);
                }
            });
        });
    });
    opts.detach();
}

/// Each panel, given a hand by `f`.
pub fn each(cx: &mut App, mut f: impl FnMut(&mut Panel, &mut Window, &mut Context<Panel>)) {
    if !cx.has_global::<Panels>() {
        return;
    }
    let handles: Vec<_> = cx.global::<Panels>().windows.iter().flatten().copied().collect();
    for h in handles {
        let _ = h.update(cx, |p, window, cx| f(p, window, cx));
    }
}

/// Whether any panel shows: an update then waits for a restart instead of taking it away mid-game.
pub fn any_shown(cx: &App) -> bool {
    cx.try_global::<Panels>().is_some_and(|p| p.shown.iter().any(|s| *s))
}

/// A game frame moved: shown panels follow it.
pub fn reposition(shell: &Shell, cx: &mut App) {
    if !cx.has_global::<Panels>() {
        return;
    }
    let shown = cx.global::<Panels>().shown;
    for which in Which::ALL {
        if !shown[which.index()] {
            continue;
        }
        if let Some(h) = cx.global::<Panels>().windows[which.index()] {
            let s = shell.clone();
            let _ = h.update(cx, |_, window, cx| position(which, &s, window, cx));
        }
    }
}

// ---- drawing ----

fn frame_div() -> Div {
    div()
        .m(px(8.))
        .rounded(px(8.))
        .bg(rgba_of(0x0b0a08, 0.96))
        .border_1()
        .border_color(c(0x6e5a3a))
        .shadow_md()
        .flex()
        .flex_col()
        .text_color(c(INK))
        .font_family(BODY)
}

fn banner(ic: Icon, text: gpui::StyledText) -> Div {
    div()
        .flex()
        .gap(px(7.))
        .px(px(9.))
        .py(px(7.))
        .rounded(px(6.))
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(c(INK))
        .bg(ca(0xe04a3f1f))
        .border_1()
        .border_color(ca(0xe04a3f73))
        .child(icon(ic, 13., c(REFUND)).mt(px(1.)))
        .child(div().flex_1().child(text))
}

/// A later Tree spec the level has reached: Switch or Not now. Clicks don't start a drag.
fn spec_offer(o: &poe_tracker_core::levels::SpecOffer, cx: &mut Context<Panel>) -> Div {
    let btn = |id: &'static str, label: String, primary: bool| {
        crate::widgets::button(id, label, !primary, false).px(px(10.)).py(px(3.)).text_size(px(12.5)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .px(px(9.))
        .py(px(7.))
        .rounded(px(6.))
        .text_size(px(13.))
        .line_height(px(18.))
        .bg(ca(0xc8a2551f))
        .border_1()
        .border_color(ca(0xc8a25573))
        .child(div().flex_1().min_w(px(160.)).child(rich(&tf("spec.offer", &[("level", &o.level), ("spec", &o.title)]), Some(c(ALLOC)))))
        .child(btn("offerYes", t("spec.switch"), true).on_click(cx.listener(|p, _, _, cx| {
            let _ = core::accept_spec_offer(&p.shell);
            cx.notify();
        })))
        .child(btn("offerNo", t("spec.notNow"), false).on_click(cx.listener(|p, _, _, cx| {
            let _ = core::decline_spec_offer(&p.shell);
            cx.notify();
        })))
}

fn swatch(kind: &'static str) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, _, w, cx| minitree::swatch(kind, b.origin, w, cx)).size(px(14.)).flex_none()
}

fn mark(kind: &'static str, text: String) -> Div {
    div().flex().items_center().gap(px(5.)).child(swatch(kind)).child(text)
}

impl Panel {
    fn empty(&self, text: String) -> Div {
        div().text_size(px(14.)).line_height(px(21.)).text_color(c(DIM)).child(rich(&text, Some(c(ALLOC))))
    }

    fn corner(&mut self, cx: &mut Context<Self>) -> Div {
        let warn = self.permission.contains("NOT").then(|| banner(Icon::Warn, rich(&t("corner.noInputMonitoring"), None)));
        let points_to = |s: &str| tf("corner.goTo", &[("section", &t(&format!("section.{s}")))]);
        let body = frame_div().px(px(14.)).py(px(12.)).gap(px(10.));
        let Some(v) = self.plan.clone() else {
            return body.children(warn).child(self.empty(format!("<b>{}</b> {}", t("corner.noBuild"), points_to("build"))));
        };
        if let Some(e) = &v.error {
            return body.children(warn).child(self.empty(tf("corner.cantDraw", &[("spec", &v.spec), ("why", e)])));
        }
        if v.total == 0 {
            return body.children(warn).child(self.empty(tf("corner.noPoints", &[("spec", &v.spec)])));
        }
        let zoom = self.cam.borrow().zoom;
        let zm = if (zoom - 1.).abs() > 1e-3 { format!(" · ×{zoom:.1}") } else { String::new() };
        let who = if v.character.is_empty() { String::new() } else { format!("<b>{}</b> · ", v.character) };
        let hd = div()
            .id("hd")
            .flex()
            .items_baseline()
            .justify_between()
            .gap(px(12.))
            .child(div().min_w_0().truncate().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)).line_height(px(19.)).text_color(c(ALLOC)).child(v.spec.clone()))
            .child(div().flex_none().max_w(gpui::relative(0.6)).truncate().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(c(DIM)).child(rich(&format!("{who}{} / {}{zm}", v.done, v.total), Some(c(INK)))));
        let hd = self.draggable(hd, cx);
        let bar = div().h(px(5.)).bg(c(FAINT)).rounded(px(2.)).overflow_hidden().child(div().h_full().w(gpui::relative(v.done as f32 / v.total.max(1) as f32)).bg(c(ALLOC)));
        let stopped = v.stopped.as_ref().map(|s| banner(Icon::Pause, rich(s, None)));
        let offer = v.spec_offer.as_ref().map(|o| spec_offer(o, cx));
        // the stage: the Mini-tree, with the Ascendancy inset over its bottom-left corner
        let cam = self.cam.clone();
        let hits = self.hits.clone();
        let v2 = v.clone();
        let dim = v.stopped.is_some();
        let tree = canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| {
                let t = Tree::of(&v2);
                let o = Opts { lead: true, ..Opts::default() };
                let mut cam = cam.borrow_mut();
                cam.screen = Some(bounds);
                let Some(f) = minitree::frame_for(&t, f32::from(bounds.size.width), f32::from(bounds.size.height), &mut cam, o) else { return };
                drop(cam);
                w.with_content_mask(Some(gpui::ContentMask { bounds }), |w| {
                    *hits.borrow_mut() = minitree::paint(&t, Xf::new(f, bounds), o, w, cx);
                });
            },
        )
        .w(px(392.))
        .h(px(392. * 0.72))
        .when(dim, |c| c.opacity(0.35));
        let mut stage = div()
            .id("stage")
            .relative()
            .child(tree)
            .on_scroll(cx.listener(|p, e: &ScrollEvent, _, cx| {
                let (dy, lines) = match e.delta {
                    gpui::ScrollDelta::Lines(d) => (-d.y, true),
                    gpui::ScrollDelta::Pixels(d) => (-f32::from(d.y), false),
                };
                if p.cam.borrow_mut().wheel(e.position, dy, lines) {
                    let z = p.cam.borrow().zoom;
                    prefs::update(|pr| pr.zoom = z);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|p, e: &MouseDownEvent, _, cx| {
                    p.cam.borrow_mut().start_drag(e.position);
                    cx.notify();
                }),
            );
        if let Some(a) = v.asc.clone() {
            let min = self.asc_min;
            let head = div()
                .id("asc-hd")
                .flex()
                .justify_between()
                .gap(px(6.))
                .px(px(6.))
                .pt(px(3.))
                .when(min, |d| d.pb(px(3.)))
                .font_family(DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(11.5))
                .text_color(c(ALLOC))
                .whitespace_nowrap()
                .cursor_pointer()
                .child(div().flex().items_baseline().gap(px(4.)).child(div().text_size(px(9.)).child(if min { "▸" } else { "▾" })).child(crate::main_window::asc_name(&a.name).to_string()))
                .child(div().font_family(BODY).font_weight(FontWeight::SEMIBOLD).text_color(c(DIM)).child(format!("{} / {}", a.done, a.total)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|p, _, _, cx| {
                    p.asc_min = !p.asc_min;
                    let m = p.asc_min;
                    prefs::update(|pr| pr.asc_min = m);
                    cx.notify();
                }));
            let inset = div()
                .absolute()
                .left_0()
                .bottom_0()
                .when(!min, |d| d.w(px(140.)))
                .bg(rgba_of(0x0b0a08, 0.96))
                .border_1()
                .border_color(c(0x6e5a3a))
                .rounded(px(6.))
                .overflow_hidden()
                .child(head)
                .when(!min, |d| d.child(crate::sections::asc_inset(a, v.pending.clone(), 148., false)));
            stage = stage.child(inset);
        }
        // the legend shows each mark as the tree draws it, so no state is told by colour alone
        let mut meta = div().flex().flex_col().gap(px(4.)).text_size(px(13.)).text_color(c(DIM));
        if v.next.is_empty() {
            meta = meta.child(div().text_color(c(ALLOC)).child(match &v.next_spec {
                Some(s) => tf("corner.completeNext", &[("spec", s)]),
                None => t("corner.complete"),
            }));
        } else {
            let mut legend = div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(2.));
            legend = legend.child(mark("next", tf("legend.next", &[("count", &v.next.len())]))).child(mark("taken", t("legend.taken")));
            if !v.refunds.is_empty() {
                legend = legend.child(mark("refund", t("legend.refund")));
            }
            if !v.pending.is_empty() {
                legend = legend.child(mark("pending", t("legend.pending")));
            }
            meta = meta.child(legend.child(mark("later", t("legend.later"))));
        }
        // a mastery among the Next points: the Mini-tree has room for its name only, so the
        // effect to pick in the game's mastery window is spelled out here
        let mut picks: Vec<_> = v.nodes.iter().filter(|n| n.i > 0 && n.k == "mastery" && !n.d.is_empty()).collect();
        picks.sort_by_key(|n| n.i);
        for n in picks {
            let text = tf("corner.masteryPick", &[("mastery", &n.n.split(" → ").next().unwrap_or("")), ("effect", &n.d.join(" / "))]);
            meta = meta.child(
                div()
                    .flex()
                    .items_start()
                    .text_color(c(INK))
                    .child(div().flex_none().min_w(px(16.)).h(px(16.)).mr(px(6.)).mt(px(1.)).rounded(px(8.)).bg(c(NEXT)).text_color(c(SCENE)).font_family(MONO).text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).flex().items_center().justify_center().child(n.i.to_string()))
                    .child(div().flex_1().child(rich(&text, None))),
            );
        }
        if !v.refunds.is_empty() {
            meta = meta.child(div().flex().items_start().gap(px(5.)).text_color(c(REFUND)).child(swatch("refund")).child(tf("corner.refunds", &[("count", &v.refunds.len()), ("nodes", &v.refunds.join(", "))])));
        }
        if let Some(n) = &v.pending_note {
            meta = meta.child(div().flex().items_start().gap(px(5.)).child(swatch("pending")).child(rich(&tf("corner.pendingRefund", &[("nodes", n)]), None)));
        }
        if !v.notices.is_empty() {
            meta = meta.child(div().text_color(c(PLAN)).child(v.notices.join(" · ")));
        }
        // the controls hint: shown on the first few launches, then only while the mouse is on the panel
        if self.fresh || self.hovered {
            meta = meta.child(div().child(rich(&tf("corner.keys", &[("key", &self.hotkey)]), None)));
        }
        body.child(hd).child(bar).children(stopped).children(offer).children(warn).child(stage).child(meta)
    }

    fn gem_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let body = frame_div().px(px(12.)).py(px(10.)).gap(px(9.)).text_size(px(13.5));
        let keys = (self.hovered).then(|| div().text_size(px(12.)).text_color(c(PLAN)).child(rich(&tf("gempanel.keys", &[("key", &self.hotkey)]), None)));
        let Some(v) = self.gems.clone() else {
            return body.child(self.empty(format!("<b>{}</b> {}", t("corner.noBuild"), tf("corner.goTo", &[("section", &t("section.build"))])))).children(keys);
        };
        let cmp = v.comparison.as_ref();
        let left = cmp.map_or(0, |c| c.counts.missing + c.counts.unlinked + c.counts.remove);
        let title = v.skill_set.and_then(|i| v.skill_sets.get(i).cloned()).unwrap_or_else(|| t("section.gems"));
        let stale = v.as_of.is_some_and(|a| core::now_secs().saturating_sub(a) > 600);
        let when = if v.busy {
            div().child(t("gems.importingShort"))
        } else if let Some(a) = v.as_of {
            div().when(stale, |d| d.text_color(c(REFUND)).font_weight(FontWeight::SEMIBOLD)).child(tf("gems.asOf", &[("when", &ago(a))]))
        } else {
            div()
        };
        let head = div()
            .id("hd")
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().truncate().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)).line_height(px(19.)).text_color(c(ALLOC)).child(title))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(8.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(DIM))
                    .child(div().text_color(c(INK)).child(match cmp {
                        Some(_) if left > 0 => tf("gems.toSortOut", &[("count", &left)]),
                        Some(_) => t("gems.allSet"),
                        None => String::new(),
                    }))
                    .child(when),
            );
        let head = self.draggable(head, cx);
        let mut parts: Vec<AnyElement> = Vec::new();
        if let Some(n) = &v.notice {
            parts.push(div().text_color(c(DIM)).line_height(px(19.)).child(n.clone()).into_any_element());
        }
        let gmark = |st: &str| {
            let (ic, color, word) = match st {
                "missing" => (Icon::Plus, NEXT, Some(t("gemState.missing"))),
                "unlinked" => (Icon::Unlink, UNLINKED, Some(t("gemState.unlinked"))),
                "remove" => (Icon::Minus, REFUND, Some(t("gemState.remove"))),
                _ => (Icon::Check, ALLOC, None),
            };
            div().flex().items_center().gap(px(4.)).text_size(px(12.)).font_weight(FontWeight::BOLD).whitespace_nowrap().text_color(c(color)).child(icon(ic, 13., c(color))).children(word)
        };
        if let Some(c_) = cmp {
            if left == 0 {
                parts.push(div().flex().items_center().gap(px(4.)).text_color(c(ALLOC)).font_weight(FontWeight::SEMIBOLD).child(gmark("had")).child(t("gems.allMatch")).into_any_element());
            } else {
                // one grid per group, so the state column fits its longest word and stays aligned
                let row = |m: Div, name: Div| div().flex().items_center().gap(px(8.)).py(px(1.)).child(div().min_w(px(80.)).child(m)).child(name.flex_1().min_w_0().truncate());
                for g in &c_.groups {
                    let todo: Vec<_> = g.gems.iter().filter(|r| matches!(r.status, Status::Missing | Status::Unlinked)).collect();
                    if g.heading || todo.is_empty() {
                        continue;
                    }
                    let mut grp = div().flex().flex_col().child(
                        div()
                            .mb(px(3.))
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(13.5))
                            .child(g.title.clone())
                            .when(!g.slot.is_empty(), |d| d.child(div().font_weight(FontWeight::NORMAL).text_color(c(DIM)).child(format!(" · {}", g.slot))).flex().gap(px(4.))),
                    );
                    for r in todo {
                        let st = if r.status == Status::Missing { "missing" } else { "unlinked" };
                        grp = grp.child(row(gmark(st), div().child(r.name.clone())));
                    }
                    parts.push(grp.when(stale, |d| d.opacity(0.5)).into_any_element());
                }
                if !c_.remove.is_empty() {
                    let mut grp = div().flex().flex_col().child(div().mb(px(3.)).font_weight(FontWeight::BOLD).child(t("gemState.remove")));
                    for x in &c_.remove {
                        grp = grp.child(row(gmark("remove"), div().flex().gap(px(4.)).child(x.name.clone()).child(div().text_color(c(DIM)).child(format!("· {}", x.slot)))));
                    }
                    parts.push(grp.when(stale, |d| d.opacity(0.5)).into_any_element());
                }
            }
        }
        if cmp.is_none() && v.notice.is_none() {
            parts.push(div().text_color(c(DIM)).child(t(if v.busy { "gems.importing" } else { "gems.notImported" })).into_any_element());
        }
        if let Some(sw) = &v.swap {
            parts.push(gp::gem_swap(sw, 12.5, Some(4)).into_any_element());
        }
        body.child(head).children(parts).children(keys)
    }

    fn guide_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let body = frame_div().px(px(12.)).pt(px(8.)).pb(px(6.)).gap(px(5.)).text_size(px(15.)).line_height(px(21.75)).rounded(px(6.));
        let Some(v) = self.guide.clone() else { return body };
        let total = v.total;
        let nav_btn = |id: &'static str, label: &'static str, disabled: bool, go: i64, cx: &mut Context<Panel>| {
            let b = div()
                .id(id)
                .px(px(9.))
                .line_height(px(22.))
                .rounded(px(6.))
                .border_1()
                .border_color(c(LINE))
                .bg(c(SCENE2))
                .font_weight(FontWeight::BOLD)
                .text_size(px(15.))
                .child(label);
            if disabled {
                b.opacity(0.35)
            } else {
                b.cursor_pointer().hover(|s| s.border_color(c(ALLOC)).text_color(c(ALLOC))).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(move |p, _, _, cx| {
                    let step = p.guide.as_ref().map_or(0, |g| g.step) as i64 + go;
                    let _ = core::guide_jump(&p.shell, step.max(0) as usize);
                    cx.notify();
                }))
            }
        };
        let nav = div().flex().gap(px(4.)).child(nav_btn("prev", "‹", v.step == 0, -1, cx)).child(nav_btn("next", "›", v.step >= total, 1, cx));
        let keys = self.hovered.then(|| tf("guidepanel.keys", &[("key", &self.hotkey)]));
        let footer = |left: String, exp: Option<Div>, p: &mut Panel, cx: &mut Context<Panel>| {
            let f = div()
                .id("footer")
                .flex()
                .justify_between()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(DIM))
                .child(left)
                .children(keys.clone().map(|k| div().child(rich(&k, None))))
                .children(exp)
                .child(nav);
            p.draggable(f, cx)
        };
        let shell = self.shell.clone();
        let after: gp::Toggle = Rc::new(move |id: &str, done: bool, _: &mut App| drop(core::guide_after(&shell, id, done)));
        if v.step >= total {
            let f = footer(t("guidepanel.actsDone"), None, self, cx);
            let list = div().flex().flex_col().gap(px(4.)).child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(14.)).text_color(c(ALLOC)).child(t("after.title"))).child(gp::after_list(&v, 13.5, &after));
            let done = div().text_size(px(13.)).text_color(c(DIM)).child(rich(&t("guidepanel.done"), None));
            return body.children(gp::warning_line(&v)).child(done).child(list).child(f);
        }
        let Some(s) = v.steps.first() else { return body };
        let copied = self.copied.as_ref().map(|(s, _)| s.clone());
        let mut list = div().flex().flex_col().gap(px(2.));
        let n = s.lines.len();
        for (i, l) in s.lines.iter().enumerate() {
            let last = i == n - 1 && s.to.is_some();
            let mut li = div().flex().flex_col().when(last, |d| d.border_t_1().border_color(c(EDGE)).mt(px(2.)).pt(px(3.))).when(l.optional, |d| d.opacity(0.7));
            let mut head = div().flex().flex_wrap().items_center().gap_x(px(4.));
            if l.optional {
                head = head.child(gp::optional_tag());
            }
            head = head.child(gp::line(&l.parts, v.level, false, c(INK), 15.)).child(gp::flow(gp::reward(l), c(INK), 15.));
            li = li.child(head);
            for sub in &l.subs {
                li = li.child(div().pl(px(18.)).text_size(px(13.5)).text_color(c(DIM)).child(gp::line(sub, v.level, false, c(DIM), 13.5)));
            }
            if !l.gems.is_empty() {
                let mut gems = div().pl(px(18.)).mt(px(2.)).flex().flex_wrap().gap_x(px(14.)).gap_y(px(2.)).text_size(px(13.8));
                for g in &l.gems {
                    let name = g.name.clone();
                    let el = div()
                        .id(gpui::SharedString::from(format!("gem-{name}")))
                        .flex()
                        .items_baseline()
                        .cursor(gpui::CursorStyle::DragCopy)
                        .hover(|s| s.text_color(c(ALLOC)).underline())
                        .child(name.clone())
                        .when(copied.as_deref() == Some(name.as_str()), |d| d.child(div().ml(px(6.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ALLOC)).child(t("guide.copied"))))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |p, _, _, cx| p.copy(&name, cx)));
                    gems = gems.child(gp::gem(g, el.into_any_element()));
                }
                li = li.child(gems);
            }
            let shops = l.shop.len();
            for (k, q) in l.shop.iter().enumerate() {
                let label = if shops > 1 { tf("guide.shop.part", &[("n", &(k + 1))]) } else { tf("guide.shop", &[("n", &(k + 1))]) };
                let q2 = q.clone();
                li = li.child(
                    div()
                        .pl(px(18.))
                        .text_size(px(13.5))
                        .flex()
                        .flex_wrap()
                        .gap_x(px(6.))
                        .child(div().id(("shop", i * 10 + k)).font_weight(FontWeight::SEMIBOLD).text_color(c(NEXT)).cursor(gpui::CursorStyle::DragCopy).child(label).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(move |p, _, _, cx| p.copy(&q2, cx))))
                        .child(div().font_family(MONO).text_size(px(12.)).opacity(0.8).child(q.clone())),
                );
            }
            list = list.child(li);
        }
        let mut out = body.children(gp::warning_line(&v));
        if let Some(town) = gp::town(s) {
            out = out.child(town);
        }
        out = out.child(list);
        let stats = gp::stats(&v);
        if !stats.is_empty() {
            out = out.child(div().flex().flex_wrap().gap_x(px(14.)).gap_y(px(2.)).mt(px(6.)).mb(px(2.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).children(stats.into_iter().map(|(d, _)| d)));
        }
        let exp = gp::exp(&v).map(|(d, _)| d);
        let f = footer(tf("guidepanel.where", &[("act", &s.act), ("step", &(v.step + 1)), ("total", &total)]), exp, self, cx);
        out.child(f)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.which {
            Which::Corner => self.corner(cx),
            Which::Gems => self.gem_panel(cx),
            Which::Guide => self.guide_panel(cx),
        };
        let fitted = self.fitted.clone();
        let which = self.which;
        let shell = self.shell.clone();
        // the window follows the panel's height (plus its 8px margins), so the empty space under
        // it doesn't catch clicks meant for the game
        let measure = canvas(
            |_, _, _| (),
            move |b, _, window, cx| {
                let h = f32::from(b.size.height).clamp(80., 900.);
                if (h - fitted.get()).abs() > 0.5 {
                    fitted.set(h);
                    window.resize(size(px(which.width()), px(h)));
                    // a panel near the bottom of the game window has to stay inside it
                    position(which, &shell, window, cx);
                }
            },
        )
        .absolute()
        .inset_0();
        div()
            .id("panel-root")
            .w(px(self.which.width()))
            .flex()
            .flex_col()
            .on_hover(cx.listener(|p, on: &bool, _, cx| {
                p.hovered = *on;
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|p, e: &MouseMoveEvent, window, cx| {
                if p.grab.is_some() {
                    p.drag_move(e, window, cx);
                    return;
                }
                if p.cam.borrow().drag.is_some() {
                    if e.pressed_button != Some(MouseButton::Left) {
                        p.cam.borrow_mut().end_drag();
                    } else {
                        p.cam.borrow_mut().drag_to(e.position);
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|p, _: &MouseUpEvent, window, cx| {
                    p.drag_end(window);
                    if p.cam.borrow_mut().end_drag() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|p, _: &MouseUpEvent, window, cx| {
                    p.drag_end(window);
                    if p.cam.borrow_mut().end_drag() {
                        cx.notify();
                    }
                }),
            )
            .child(div().relative().child(content).child(measure))
    }
}
