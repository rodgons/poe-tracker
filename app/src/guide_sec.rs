// The Guide section: the whole Leveling guide by act; done steps step back behind a check, the
// current one outlined and tinted, any step clickable to make it current.
use crate::guide_parts::{self as gp};
use crate::icons::{icon, Icon};
use crate::main_window::{bar, Main};
use crate::text::{t, tf};
use crate::theme::*;
use crate::widgets::small_button;
use gpui::{div, list, prelude::*, px, AnyElement, App, Context, FontWeight, WeakEntity, Window};
use poe_tracker_core::app::{self as core, GuideView};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub enum GRow {
    Act(u8),
    Step(usize),
    Done,
    /// After the campaign
    After,
    Credit,
}

/// Lays the guide out as list rows, after the guide view changed.
pub fn rows(m: &mut Main) {
    let Some(v) = &m.guide else { return };
    let mut out = Vec::new();
    let mut act = 0;
    for (i, s) in v.steps.iter().enumerate() {
        if s.act != act {
            act = s.act;
            out.push(GRow::Act(act));
        }
        out.push(GRow::Step(i));
    }
    if v.step >= v.steps.len() {
        out.push(GRow::Done);
    }
    out.push(GRow::After);
    out.push(GRow::Credit);
    let same = out.len() == m.guide_rows.len();
    m.guide_rows = Rc::new(out);
    if same {
        m.guide_list.remeasure();
    } else {
        m.guide_list.reset(m.guide_rows.len());
    }
}

/// A gem name that copies on click, with "Copied" beside it for a moment.
fn copy_piece(weak: &WeakEntity<Main>, name: &str, copied: bool, hint: String) -> AnyElement {
    let n = name.to_string();
    let w = weak.clone();
    let w2 = weak.clone();
    div()
        .flex()
        .items_baseline()
        .child(
            div()
                .id(gpui::SharedString::from(format!("gc-{n}")))
                .cursor(gpui::CursorStyle::DragCopy)
                .hover(|s| s.text_color(c(ALLOC)).underline())
                .child(n.clone())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = w.update(cx, |m, cx| m.copy(&n, cx));
                })
                .on_hover(move |on, _, cx| {
                    let hint = hint.clone();
                    let _ = w2.update(cx, |m, cx| if *on { m.show_tip(u64::MAX - 1, crate::tip::Tip::Hint(hint), cx) } else { m.hide_tip_of(u64::MAX - 1, cx) });
                }),
        )
        .when(copied, |d| d.child(div().ml(px(6.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ALLOC)).child(t("guide.copied"))))
        .into_any_element()
}

fn step_el(v: &GuideView, i: usize, weak: &WeakEntity<Main>, copied: Option<&str>) -> AnyElement {
    let s = &v.steps[i];
    let state = if i < v.step {
        "done"
    } else if i == v.step {
        "cur"
    } else {
        ""
    };
    let base = if state == "done" { c(PLAN) } else { c(INK) };
    let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(2.));
    if let Some(town) = gp::town(s) {
        body = body.child(town);
    }
    for l in &s.lines {
        let mut words = Vec::new();
        let mut line = div().flex().flex_col().when(l.optional, |d| d.opacity(0.7));
        let mut head = div().flex().flex_wrap().items_center().gap_x(px(4.));
        if l.optional {
            head = head.child(gp::optional_tag());
        }
        words.extend(gp::reward(l));
        head = head.child(gp::line(&l.parts, v.level, state == "done", base, 15.)).child(gp::flow(words, base, 15.));
        line = line.child(head);
        for sub in &l.subs {
            line = line.child(div().pl(px(18.)).text_size(px(14.)).text_color(c(DIM)).child(gp::line(sub, v.level, false, c(DIM), 14.)));
        }
        if !l.gems.is_empty() {
            let gems = l.gems.iter().map(|g| {
                let name = copy_piece(weak, &g.name, copied == Some(g.name.as_str()), t("guide.clickToCopy"));
                gp::gem(g, name).when(state == "done", |d| d.opacity(0.7))
            });
            line = line.child(div().pl(px(18.)).mt(px(2.)).flex().flex_wrap().gap_x(px(14.)).gap_y(px(2.)).text_size(px(13.8)).children(gems));
        }
        let shops = l.shop.len();
        for (k, q) in l.shop.iter().enumerate() {
            let label = if shops > 1 { tf("guide.shop.part", &[("n", &(k + 1))]) } else { tf("guide.shop", &[("n", &(k + 1))]) };
            let w = weak.clone();
            let q2 = q.clone();
            let lab = div()
                .id(gpui::SharedString::from(format!("shop-{i}-{k}")))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(NEXT))
                .cursor(gpui::CursorStyle::DragCopy)
                .hover(|s| s.underline())
                .child(label)
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = w.update(cx, |m, cx| m.copy(&q2, cx));
                });
            line = line.child(
                div()
                    .pl(px(18.))
                    .text_size(px(13.5))
                    .flex()
                    .flex_wrap()
                    .gap_x(px(6.))
                    .child(lab)
                    .child(div().font_family(MONO).text_size(px(12.)).opacity(0.8).child(q.clone()))
                    .when(copied == Some(q.as_str()), |d| d.child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ALLOC)).child(t("guide.copied")))),
            );
        }
        body = body.child(line);
    }
    if let Some(notes) = &s.notes {
        let url = notes.clone();
        let w = weak.clone();
        let hint = t("guide.notesHint");
        body = body.child(
            div().mt(px(3.)).text_size(px(13.5)).flex().child(
                div()
                    .id(("notes", i))
                    .text_color(c(DIM))
                    .cursor_pointer()
                    .hover(|s| s.text_color(c(ALLOC)).underline())
                    .child(format!("{} ↗", t("guide.notes")))
                    .on_click(move |_, _, cx| {
                        // in the browser, without making the step current
                        cx.stop_propagation();
                        let _ = core::open_link(&url);
                    })
                    .on_hover(move |on, _, cx| {
                        let hint = hint.clone();
                        let _ = w.update(cx, |m, cx| if *on { m.show_tip(u64::MAX - 2, crate::tip::Tip::Hint(hint), cx) } else { m.hide_tip_of(u64::MAX - 2, cx) });
                    }),
            ),
        );
    }
    let n: AnyElement = if state == "done" {
        icon(Icon::Check, 14., c(ALLOC)).mt(px(4.)).into_any_element()
    } else {
        div()
            .text_size(px(if state == "cur" { 15. } else { 13. }))
            .font_weight(if state == "cur" { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
            .text_color(if state == "cur" { c(NEXT) } else { c(PLAN) })
            .child((i + 1).to_string())
            .into_any_element()
    };
    let w = weak.clone();
    let cur = state == "cur";
    let hint = t(if cur { "guide.current" } else { "guide.makeCurrent" });
    let wh = weak.clone();
    div()
        .px(px(20.))
        .child(
            div()
                .id(("gstep", i))
                .max_w(px(840.))
                .mx_auto()
                .w_full()
                .flex()
                .gap(px(10.))
                .px(px(10.))
                .py(px(8.))
                .my(px(1.))
                .rounded(px(8.))
                .border_1()
                .border_color(if cur { c(NEXT) } else { gpui::transparent_black() })
                .when(cur, |d| d.bg(ca(NEXT_BG)).shadow_md())
                .when(!cur, |d| d.hover(|s| s.border_color(c(EDGE)).bg(c(CARD))).cursor_pointer())
                .text_color(base)
                .text_size(px(15.))
                .line_height(px(22.5))
                .child(div().w(px(34.)).flex_none().flex().justify_end().child(n))
                .child(body)
                .on_click(move |_, _, cx| {
                    if !cur {
                        let _ = w.update(cx, |m, _| drop(core::guide_jump(&m.shell, i)));
                    }
                })
                .on_hover(move |on, _, cx| {
                    let hint = hint.clone();
                    let _ = wh.update(cx, |m, cx| if *on { m.show_tip(u64::MAX - 3, crate::tip::Tip::Hint(hint), cx) } else { m.hide_tip_of(u64::MAX - 3, cx) });
                }),
        )
        .into_any_element()
}

/// Ticks through the Main window's shell: `trial` a Trial of Ascendancy, else an After the campaign item.
fn toggle(weak: &WeakEntity<Main>, trial: bool) -> gp::Toggle {
    let w = weak.clone();
    Rc::new(move |id: &str, done: bool, cx: &mut App| {
        let _ = w.update(cx, |m, _| if trial { core::guide_trial(&m.shell, id, done) } else { core::guide_after(&m.shell, id, done) });
    })
}

fn row_el(v: &GuideView, row: GRow, weak: &WeakEntity<Main>, copied: Option<&str>) -> AnyElement {
    match row {
        GRow::Act(act) => {
            // until the Guide is past the act, it can be marked done
            let next = v.steps.iter().position(|s| s.act > act).unwrap_or(v.steps.len());
            let done_button = (v.step < next).then(|| {
                let (w, wh) = (weak.clone(), weak.clone());
                let hint = tf("guide.actDoneHint", &[("act", &act)]);
                let tip = u64::MAX - 100 - act as u64;
                small_button(("actDone", act as usize), t("guide.actDone"), false)
                    .ml_auto()
                    .font_family(BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .px(px(10.))
                    .text_size(px(12.5))
                    .on_click(move |_, _, cx| {
                        let _ = w.update(cx, |m, cx| {
                            m.hide_tip_of(tip, cx);
                            if core::guide_complete_act(&m.shell, act).is_ok() {
                                // the list scrolls on to the next act's heading (or the end)
                                m.load_guide(cx);
                                let to = m.guide_rows.iter().position(|r| matches!(r, GRow::Act(a) if *a > act)).or_else(|| m.guide_rows.iter().position(|r| matches!(r, GRow::Done)));
                                if let Some(ix) = to {
                                    m.guide_list.scroll_to(gpui::ListOffset { item_ix: ix, offset_in_item: px(0.) });
                                }
                                cx.notify();
                            }
                        });
                    })
                    .on_hover(move |on, _, cx| {
                        let hint = hint.clone();
                        let _ = wh.update(cx, |m, cx| if *on { m.show_tip(tip, crate::tip::Tip::Hint(hint), cx) } else { m.hide_tip_of(tip, cx) });
                    })
            });
            div()
                .px(px(20.))
                .child(
                    display(div(), 17.)
                        .max_w(px(840.))
                        .mx_auto()
                        .w_full()
                        .pt(px(18.))
                        .pb(px(8.))
                        .px(px(6.))
                        .mb(px(4.))
                        .border_b_1()
                        .border_color(c(PANEL_EDGE))
                        .flex()
                        .items_baseline()
                        .child(tf("guide.act", &[("act", &act)]))
                        .children(gp::act_time(v, act))
                        .children(gp::act_extras(v, act))
                        .children(done_button),
                )
                .children(gp::act_trials(v, act, &toggle(weak, true)).map(|d| div().max_w(px(840.)).mx_auto().w_full().px(px(6.)).pb(px(6.)).child(d)))
                .into_any_element()
        }
        GRow::Step(i) => step_el(v, i, weak, copied),
        GRow::Done => div()
            .px(px(20.))
            .child(div().max_w(px(840.)).mx_auto().w_full().my(px(14.)).px(px(12.)).py(px(10.)).rounded(px(8.)).bg(ca(ALLOC_BG)).border_1().border_color(ca(0xd9b45a80)).text_color(c(ALLOC)).font_weight(FontWeight::SEMIBOLD).child(t("guide.done")))
            .into_any_element(),
        GRow::After => div()
            .px(px(20.))
            .child(
                div()
                    .max_w(px(840.))
                    .mx_auto()
                    .w_full()
                    .mt(px(18.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c(PANEL_EDGE))
                    .child(display(div(), 15.).mb(px(8.)).text_color(c(ALLOC)).child(t("after.title")))
                    .child(gp::after_list(v, 14., &toggle(weak, false))),
            )
            .into_any_element(),
        GRow::Credit => {
            let ours = v.cyclon.len();
            let route = if ours == 10 { t("guide.credit.ours") } else { tf("guide.credit.some", &[("count", &ours)]) };
            let text = format!("{} {}", tf("guide.credit", &[("route", &route)]), t(if v.gems { "guide.credit.gems" } else { "guide.credit.noGems" }));
            div()
                .px(px(20.))
                .pb(px(32.))
                .child(div().max_w(px(840.)).mx_auto().w_full().mt(px(22.)).px(px(6.)).text_size(px(13.5)).text_color(c(PLAN)).child(crate::text::rich(&text, None)))
                .into_any_element()
        }
    }
}

pub fn guide(m: &mut Main, cx: &mut Context<Main>) -> AnyElement {
    let Some(v) = m.guide.clone() else { return div().into_any_element() };
    let v = Rc::new(v);
    let (total, done) = (v.steps.len(), v.step.min(v.steps.len()));
    let mut top = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(6.))
        .px(px(20.))
        .py(px(10.))
        .min_h(px(52.))
        .bg(c(SCENE))
        .border_b_1()
        .border_color(c(EDGE))
        .child(div().flex_1().min_w(px(120.)).flex().items_center().gap(px(10.)).child(bar(if total > 0 { done as f32 / total as f32 } else { 0. })).child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(format!("{done} / {total}"))));
    if let Some((d, title)) = gp::exp(&v) {
        let el = div().id("exp").child(d);
        top = top.child(m.hint(el, title, cx));
    }
    let stats = gp::stats(&v);
    if !stats.is_empty() {
        let mut row = div().flex().flex_wrap().gap_x(px(14.)).gap_y(px(2.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD);
        for (k, (d, title)) in stats.into_iter().enumerate() {
            let el = div().id(("stat", k)).child(d);
            row = row.child(m.hint(el, title, cx));
        }
        top = top.child(row);
    }
    if v.timer.is_some() {
        let b = small_button("timerReset", t("guide.timer.reset"), false).px(px(10.)).text_size(px(12.5)).on_click(cx.listener(|m, _, _, cx| {
            m.ask(t("guide.timer.resetConfirm"), |m, _, _| drop(core::guide_timer_reset(&m.shell)), cx);
        }));
        top = top.child(m.hint(b, t("guide.timer.resetHint"), cx));
    }
    if v.timer.as_ref().is_some_and(|tm| tm.exportable) {
        let b = small_button("splitsExport", t("guide.split.export"), false).px(px(10.)).text_size(px(12.5)).on_click(cx.listener(|m, _, window, cx| export_splits(m, window, cx)));
        top = top.child(m.hint(b, t("guide.split.exportHint"), cx));
        if let Some((note, _)) = m.flash.get("splitsExport") {
            top = top.child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(OK)).child(note.clone()));
        }
    }
    top = top.child(m.bandit_select.clone());
    if m.guide_jump {
        m.guide_jump = false;
        if let Some(ix) = m.guide_rows.iter().position(|r| matches!(r, GRow::Step(i) if *i == v.step)) {
            m.guide_list.scroll_to_reveal_item(ix.saturating_sub(2));
        }
    }
    let rows = m.guide_rows.clone();
    let weak = m.weak.clone();
    let copied = m.copied.as_ref().map(|(s, _)| s.clone());
    let lst = list(m.guide_list.clone(), move |ix, _: &mut Window, _: &mut App| match rows.get(ix) {
        Some(r) => row_el(&v, *r, &weak, copied.as_deref()),
        None => div().into_any_element(),
    })
    .flex_1()
    .size_full();
    div().flex_1().flex().flex_col().min_h_0().child(top).child(div().flex_1().min_h_0().child(lst)).into_any_element()
}

/// Writes the act splits as a LiveSplit file where the player picks.
fn export_splits(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) {
    let Some(text) = core::splits_file(&m.shell.state.lock().unwrap_or_else(|e| e.into_inner())) else { return };
    let dir = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default();
    let rx = cx.prompt_for_new_path(&dir, Some("POE Tracker.lss"));
    cx.spawn_in(window, async move |this, cx| {
        let Ok(Ok(Some(path))) = rx.await else { return };
        let note = match std::fs::write(&path, text) {
            Ok(()) => tf("guide.split.exported", &[("file", &path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())]),
            Err(e) => e.to_string(),
        };
        let _ = this.update(cx, |m, cx| m.flash("splitsExport", note, cx));
    })
    .detach();
}
