// The Build section: the Loadouts (click to follow) and the editor New, Duplicate and Edit open.
// A draft is anything changed in the editor and not saved yet: while there is one, what the
// editor shows wins over what's saved; without one, it follows the saved build.
use crate::main_window::{Main, Mode, Seed, Section};
use crate::text::{rich, t, tf};
use crate::theme::*;
use crate::widgets::{button, checkbox, radio, small_button};
use crate::prefs;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight, Window};
use poe_tracker_core::app::{self as core, SaveSetup, Setup, SpecChoice};
use poe_tracker_core::{locks::Locked, poeapi};

pub fn spec_label(s: &SpecChoice) -> String {
    let mut l = format!("{} · {}", s.title, tf("build.specPoints", &[("count", &s.points)]));
    if let Some(a) = &s.ascendancy {
        l.push_str(&format!(" · {a} {}", s.asc_points));
    }
    l
}

fn num(m: &Main, e: &gpui::Entity<crate::widgets::TextInput>, cx: &gpui::App) -> usize {
    let _ = m;
    e.read(cx).text().trim().parse().unwrap_or(0)
}

/// Hooks the editor's fields: typing makes a draft and moves the Seed where it belongs.
pub fn wire(m: &mut Main, cx: &mut Context<Main>) {
    let w = m.weak.clone();
    let draft = move |w: &gpui::WeakEntity<Main>| {
        let w = w.clone();
        move |_: &str, _: &mut Window, cx: &mut gpui::App| {
            let _ = w.update(cx, |m, cx| {
                m.ed.draft = true;
                cx.notify();
            });
        }
    };
    m.ed.name.update(cx, |i, _| i.on_change(draft(&w)));
    m.ed.input.update(cx, |i, _| i.on_change(draft(&w)));
    {
        let w = w.clone();
        m.ed.input.update(cx, |i, _| {
            i.on_enter(move |_, window, cx| {
                let _ = w.update(cx, |m, cx| m.load(window, cx));
            })
        });
    }
    {
        let w = w.clone();
        m.ed.account.update(cx, |i, _| {
            i.on_change(move |text, _, cx| {
                let text = text.to_string();
                let _ = w.update(cx, |m, cx| {
                    m.ed.draft = true;
                    if !text.trim().is_empty() {
                        m.set_seed(Seed::Import, cx);
                    }
                    // another account's characters aren't this one's: back to typing a name
                    if !m.ed.chars.is_empty() {
                        m.ed.chars.clear();
                        m.ed.found = (String::new(), false);
                    }
                    cx.notify();
                });
            })
        });
    }
    {
        let w = w.clone();
        m.ed.account.update(cx, |i, _| {
            i.on_enter(move |_, _, cx| {
                let _ = w.update(cx, |m, cx| m.find(cx));
            })
        });
    }
    {
        let w = w.clone();
        m.ed.character.update(cx, |i, _| {
            i.on_change(move |_, _, cx| {
                let _ = w.update(cx, |m, cx| {
                    m.ed.draft = true;
                    m.keep_choice(false, cx);
                    cx.notify();
                });
            })
        });
    }
    for (field, f) in [(m.ed.taken.clone(), 0), (m.ed.asc_taken.clone(), 1)] {
        let w1 = w.clone();
        let w2 = w.clone();
        field.update(cx, |i, _| {
            i.on_change(move |_, _, cx| {
                let _ = w1.update(cx, |m, cx| {
                    m.ed.draft = true;
                    m.set_seed(Seed::Hand, cx);
                    cx.notify();
                });
            });
            i.on_focus(move |_, _, cx| {
                let _ = w2.update(cx, |m, cx| m.set_seed(Seed::Hand, cx));
            });
        });
        let _ = f;
    }
    {
        let w = w.clone();
        m.ed.spec.update(cx, |s, _| {
            s.small = false;
            s.on_change(move |_, _, cx| {
                let _ = w.update(cx, |m, cx| {
                    m.ed.draft = true;
                    m.load_order(cx);
                    cx.notify();
                });
            })
        });
    }
    {
        let w = w.clone();
        m.ed.char_pick.update(cx, |s, _| {
            s.small = false;
            s.on_change(move |i, _, cx| {
                let _ = w.update(cx, |m, cx| {
                    if let Some(name) = m.ed.char_names.get(i).cloned() {
                        m.ed.character.update(cx, |f, cx| f.set(name, cx));
                    }
                    m.ed.draft = true;
                    m.keep_choice(false, cx);
                    cx.notify();
                });
            })
        });
    }
}

/// After a Language change: the spec picker's labels.
pub fn refresh_specs(m: &mut Main, cx: &mut Context<Main>) {
    if m.ed.specs.is_empty() {
        return;
    }
    let labels = m.ed.specs.iter().map(spec_label).collect();
    let sel = m.ed.spec.read(cx).selected;
    m.ed.spec.update(cx, |s, cx| s.set(labels, sel, cx));
}

impl Main {
    pub fn show_list(&mut self, cx: &mut Context<Self>) {
        self.ed.mode = None;
        self.ed.list_err.clear();
        cx.notify();
    }

    fn reset_form(&mut self, cx: &mut Context<Self>) {
        let e = &mut self.ed;
        e.load_err.clear();
        e.save_err.clear();
        e.loaded.clear();
        e.specs.clear();
        e.order.clear();
        e.picked = false;
        e.chars.clear();
        e.char_names.clear();
        e.found = (String::new(), false);
        e.spec.update(cx, |s, cx| s.set(Vec::new(), 0, cx));
        e.taken.update(cx, |i, cx| i.set("0", cx));
        e.asc_taken.update(cx, |i, cx| i.set("0", cx));
    }

    fn show_specs(&mut self, specs: Vec<SpecChoice>, chosen: usize, cx: &mut Context<Self>) {
        let labels = specs.iter().map(spec_label).collect();
        self.ed.specs = specs;
        self.ed.spec.update(cx, |s, cx| s.set(labels, chosen, cx));
        self.ed.picked = true;
        self.load_order(cx);
    }

    fn spec_index(&self, cx: &gpui::App) -> usize {
        self.ed.spec.read(cx).selected
    }

    fn load_order(&mut self, cx: &mut Context<Self>) {
        let spec = self.spec_index(cx);
        self.ed.order = core::spec_order(&self.shell.state.locked(), spec).unwrap_or_default();
        let max = self.ed.order.len();
        if num(self, &self.ed.taken, cx) > max {
            self.ed.taken.update(cx, |i, cx| i.set(max.to_string(), cx));
        }
        let amax = self.asc_max(cx);
        if num(self, &self.ed.asc_taken, cx) > amax {
            self.ed.asc_taken.update(cx, |i, cx| i.set(amax.to_string(), cx));
        }
        cx.notify();
    }

    /// The chosen spec's Ascendancy points, 0 when it has none.
    fn asc_max(&self, cx: &gpui::App) -> usize {
        self.ed.specs.get(self.spec_index(cx)).map_or(0, |s| s.asc_points)
    }

    fn set_seed(&mut self, seed: Seed, cx: &mut Context<Self>) {
        self.ed.seed = seed;
        cx.notify();
    }

    /// "Keep tracked points" is offered only for a Character the app already tracks.
    fn keep_choice(&mut self, opening: bool, cx: &mut Context<Self>) {
        if self.ed.unlinked {
            self.ed.seed = Seed::Hand;
            return;
        }
        let can = self.can_keep(cx);
        let has_account = !self.ed.account.read(cx).text().trim().is_empty();
        if opening {
            self.ed.seed = if can { Seed::Keep } else if has_account { Seed::Import } else { Seed::Hand };
        } else if !can && self.ed.seed == Seed::Keep {
            self.ed.seed = if has_account { Seed::Import } else { Seed::Hand };
        }
    }

    fn can_keep(&self, cx: &gpui::App) -> bool {
        let ch = self.ed.character.read(cx).text().trim().to_lowercase();
        self.ed.known.contains(&ch)
    }

    fn fill_editor(&mut self, s: Setup, cx: &mut Context<Self>) {
        self.ed.known = s.known.clone();
        let e = &self.ed;
        e.name.update(cx, |i, cx| i.set(s.name.clone(), cx));
        e.input.update(cx, |i, cx| i.set(s.input.clone(), cx));
        e.account.update(cx, |i, cx| i.set(s.account.clone(), cx));
        e.character.update(cx, |i, cx| i.set(s.character.clone(), cx));
        e.taken.update(cx, |i, cx| i.set(s.taken.to_string(), cx));
        e.asc_taken.update(cx, |i, cx| i.set(s.asc_taken.to_string(), cx));
        // a saved Loadout with no Character was saved unlinked; a new one starts linked
        self.ed.unlinked = s.character.is_empty() && self.ed.mode.is_some_and(|(m, _)| m != Mode::New);
        self.keep_choice(true, cx);
        if !s.specs.is_empty() {
            self.ed.loaded = format!("{} · {}", tf("build.specCount", &[("count", &s.specs.len())]), tf("build.shownOn", &[("version", &s.tree_version)]));
            self.show_specs(s.specs, s.spec, cx);
        }
    }

    pub fn open_editor(&mut self, mode: Mode, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.ed.draft && self.ed.mode.is_some() {
            self.ask(t("build.confirmContinue"), move |m, w, cx| {
                m.ed.draft = false;
                m.open_editor(mode, index, w, cx)
            }, cx);
            return;
        }
        let arg = match mode {
            Mode::New => "new",
            Mode::Copy => "copy",
            Mode::Edit => "edit",
        };
        match core::open_editor(&self.shell, arg, index) {
            Ok(s) => {
                self.ed.mode = Some((mode, index));
                self.ed.draft = false;
                self.reset_form(cx);
                self.fill_editor(s, cx);
                // a copy is new until saved
                if mode != Mode::Edit {
                    self.ed.draft = true;
                }
                if mode == Mode::Edit {
                    self.ed.input.update(cx, |i, cx| i.focus(window, cx));
                } else {
                    self.ed.name.update(cx, |i, cx| {
                        i.focus(window, cx);
                        i.select_all_text(cx);
                    });
                }
            }
            Err(e) => self.ed.list_err = e,
        }
        cx.notify();
    }

    fn leave_editor(&mut self, cx: &mut Context<Self>) {
        let leave = |m: &mut Main, _: &mut Window, cx: &mut Context<Main>| {
            core::close_editor(&mut m.shell.state.locked());
            m.ed.draft = false;
            m.show_list(cx);
        };
        if self.ed.draft {
            self.ask(t("build.confirmLeave"), leave, cx);
        } else {
            core::close_editor(&mut self.shell.state.locked());
            self.ed.draft = false;
            self.show_list(cx);
        }
    }

    pub fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ed.loading {
            return;
        }
        self.ed.load_err.clear();
        self.ed.loaded = t("common.loading");
        self.ed.loading = true;
        let input = self.ed.input.read(cx).text();
        let shell = self.shell.clone();
        let task = cx.background_spawn(async move { core::load_build(&shell, input) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |m, cx| {
                m.ed.loading = false;
                match result {
                    Ok(b) => {
                        m.ed.loaded = tf("build.specCount", &[("count", &b.specs.len())]);
                        m.ed.taken.update(cx, |i, cx| i.set("0", cx));
                        m.ed.asc_taken.update(cx, |i, cx| i.set("0", cx));
                        m.ed.draft = true;
                        m.show_specs(b.specs, b.active, cx);
                    }
                    Err(e) => {
                        m.ed.loaded.clear();
                        m.ed.load_err = e;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn show_chars(&mut self, cx: &mut Context<Self>) {
        let current: Vec<&poeapi::Character> = self.ed.chars.iter().filter(|c| c.current).collect();
        let shown: Vec<&poeapi::Character> = if self.ed.current_only { current.clone() } else { self.ed.chars.iter().collect() };
        let typed = self.ed.character.read(cx).text().trim().to_string();
        let mut names = Vec::new();
        let mut labels = Vec::new();
        if !typed.is_empty() && !shown.iter().any(|c| c.name == typed) {
            names.push(typed.clone());
            labels.push(typed.clone());
        }
        for c in &shown {
            names.push(c.name.clone());
            labels.push(format!("{} · {} {} · {}", c.name, c.class, c.level, c.league));
        }
        if typed.is_empty() {
            if let Some(first) = shown.first() {
                let n = first.name.clone();
                self.ed.character.update(cx, |i, cx| i.set(n, cx));
            }
        }
        let now = self.ed.character.read(cx).text();
        let sel = names.iter().position(|n| *n == now).unwrap_or(0);
        self.ed.char_pick.update(cx, |s, cx| s.set(labels, sel, cx));
        self.ed.char_names = names;
        let mut leagues: Vec<String> = Vec::new();
        for c in &current {
            if !leagues.contains(&c.league) {
                leagues.push(c.league.clone());
            }
        }
        let leagues = if leagues.is_empty() { t("build.theCurrentLeague") } else { leagues.join(", ") };
        self.ed.found = (
            if self.ed.current_only {
                tf("build.foundIn", &[("shown", &shown.len()), ("leagues", &leagues), ("count", &self.ed.chars.len())])
            } else {
                tf("build.foundAll", &[("count", &shown.len())])
            },
            false,
        );
        self.keep_choice(false, cx);
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        let account = self.ed.account.read(cx).text();
        if account.trim().is_empty() {
            self.ed.found = (t("build.typeAccount"), true);
            cx.notify();
            return;
        }
        self.ed.found = (t("settings.looking"), false);
        self.ed.finding = true;
        let task = cx.background_spawn(async move { poeapi::characters(&account) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |m, cx| {
                m.ed.finding = false;
                match result {
                    Ok(chars) => {
                        m.ed.chars = chars;
                        m.show_chars(cx);
                    }
                    Err(e) => m.ed.found = (e, true),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ed.save_err.clear();
        let name = self.ed.name.read(cx).text();
        let unlinked = self.ed.unlinked;
        let (character, account) = if unlinked { (String::new(), String::new()) } else { (self.ed.character.read(cx).text(), self.ed.account.read(cx).text()) };
        if name.trim().is_empty() {
            self.ed.save_err = t("build.nameIt");
            self.ed.name.update(cx, |i, cx| i.focus(window, cx));
            cx.notify();
            return;
        }
        if !unlinked && character.trim().is_empty() {
            self.ed.save_err = t("build.typeCharacter");
            cx.notify();
            return;
        }
        let importing = !unlinked && self.ed.seed == Seed::Import;
        if importing && account.trim().is_empty() {
            self.ed.save_err = t("build.typeAccountOrHand");
            cx.notify();
            return;
        }
        let keep = !unlinked && self.ed.seed == Seed::Keep;
        let taken = num(self, &self.ed.taken, cx).min(self.ed.order.len());
        let asc = num(self, &self.ed.asc_taken, cx).min(self.asc_max(cx));
        let form = SaveSetup {
            name,
            create: self.ed.mode.map(|(m, _)| m) != Some(Mode::Edit),
            keep,
            spec: self.spec_index(cx),
            account,
            character,
            taken: (!importing && !keep).then_some(taken),
            asc_taken: (!importing && !keep).then_some(asc),
        };
        self.ed.saving = Some(importing);
        let shell = self.shell.clone();
        let task = cx.background_spawn(async move { core::save_setup(&shell, form) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |m, cx| {
                m.ed.saving = None;
                match result {
                    Ok(()) => {
                        m.ed.draft = false;
                        m.show_list(cx);
                    }
                    Err(e) => m.ed.save_err = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn fieldset(d: Div) -> Div {
    panel(div()).p(px(16.)).mb(px(14.)).min_w_0().child(d)
}

fn label(s: String) -> Div {
    div().font_weight(FontWeight::BOLD).text_size(px(14.5)).mb(px(6.)).child(crate::text::rich(&s, None))
}

fn hint_text(s: String) -> Div {
    div().text_color(c(DIM)).text_size(px(14.)).child(rich(&s, Some(c(NEXT))))
}

fn err(s: &str) -> Div {
    div().text_color(c(REFUND)).min_h(px(21.)).mt(px(4.)).font_weight(FontWeight::SEMIBOLD).child(s.to_string())
}

pub fn form(inner: Div, id: &'static str, m: &mut Main) -> impl IntoElement {
    div().id(id).flex_1().overflow_y_scroll().track_scroll(&m.scroll(id)).px(px(24.)).pt(px(26.)).pb(px(36.)).child(inner.max_w(px(600.)).mx_auto())
}

pub fn build(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) -> AnyElement {
    let _ = window;
    if m.ed.mode.is_none() {
        return list(m, cx).into_any_element();
    }
    editor(m, cx).into_any_element()
}

/// Characters past which a Loadout code is too long for most chat apps.
const LONG_CODE: usize = 2000;

fn list(m: &mut Main, cx: &mut Context<Main>) -> impl IntoElement {
    let rows: Vec<_> = m.loadouts.clone();
    let only = rows.len() < 2;
    let mut d = div()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .mb(px(16.))
                .child(display(div(), 21.).flex_1().child(t("build.loadouts")))
                .child(button("loImport", t("build.importCode"), true, false).on_click(cx.listener(|m, _, window, cx| {
                    m.ed.code_open = !m.ed.code_open;
                    m.ed.code_msg = (String::new(), false);
                    if m.ed.code_open {
                        window.focus(&gpui::Focusable::focus_handle(&m.ed.code, cx), cx);
                    }
                    cx.notify();
                })))
                .child(button("loNew", t("build.newLoadout"), false, false).on_click(cx.listener(|m, _, window, cx| {
                    let i = m.active_loadout().unwrap_or(0);
                    m.open_editor(Mode::New, i, window, cx)
                }))),
        )
        .child(div().mt(px(-8.)).mb(px(14.)).text_color(c(DIM)).text_size(px(14.)).child(t("build.listHint")));
    if m.ed.code_open {
        let busy = m.ed.code_busy;
        let (msg, bad) = m.ed.code_msg.clone();
        d = d.child(
            panel(div())
                .p(px(12.))
                .mb(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(label(t("build.importCodeLabel")))
                .child(div().flex().gap(px(8.)).items_center().child(div().flex_1().min_w_0().child(m.ed.code.clone())).child(button("loImportGo", t(if busy { "build.importingCode" } else { "build.importCodeGo" }), false, busy).px(px(12.)).py(px(6.)).text_size(px(13.)).when(!busy, |b| b.on_click(cx.listener(|m, _, window, cx| import_code(m, window, cx))))))
                .child(hint_text(t("build.importCodeHint")))
                .when(!msg.is_empty(), |d| d.child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).text_color(if bad { c(REFUND) } else { c(OK) }).child(msg))),
        );
    }
    for (i, l) in rows.iter().enumerate() {
        let who = format!(
            "{} · {}",
            if l.character.is_empty() { t("build.noCharacter") } else { l.character.clone() },
            if l.spec.is_empty() { t("build.noBuild") } else { l.spec.clone() }
        );
        let use_ = div()
            .id(("use", i))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(1.))
            .px(px(10.))
            .py(px(6.))
            .cursor_pointer()
            .child(div().max_w_full().truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(15.5)).text_color(if l.active { c(ALLOC) } else { c(INK) }).child(l.name.clone()))
            .child(div().text_size(px(13.)).text_color(c(DIM)).child(who))
            .on_click(cx.listener(move |m, _, _, cx| {
                if let Err(e) = core::switch_loadout(&m.shell, i) {
                    m.ed.list_err = e;
                }
                cx.notify();
            }));
        let use_ = m.hint(use_, t(if l.active { "build.followingThis" } else { "build.followThis" }), cx);
        let edit = small_button(("edit", i), t("build.edit"), false).on_click(cx.listener(move |m, _, window, cx| m.open_editor(Mode::Edit, i, window, cx)));
        let copied = m.ed.code_row == Some(i) && m.copied.as_ref().is_some_and(|(s, _)| s.starts_with("POET1-"));
        let code = small_button(("code", i), t(if copied { "guide.copied" } else { "build.copyCode" }), false).on_click(cx.listener(move |m, _, _, cx| match core::loadout_code(&m.shell, i) {
            Ok(code) => {
                m.ed.code_row = Some(i);
                // a whole PoB code makes a long one: too long for most chats
                m.ed.code_note = if code.len() > LONG_CODE { tf("build.codeLong", &[("count", &code.len())]) } else { String::new() };
                m.copy(&code, cx);
            }
            Err(e) => {
                m.ed.list_err = e;
                cx.notify();
            }
        }));
        let code = m.hint(code, t("build.copyCodeHint"), cx);
        let mut copy = small_button(("copy", i), t("build.duplicate"), l.spec.is_empty());
        if !l.spec.is_empty() {
            copy = copy.on_click(cx.listener(move |m, _, window, cx| m.open_editor(Mode::Copy, i, window, cx)));
        } else {
            copy = m.hint(copy, t("build.nothingToCopy"), cx);
        }
        let mut del = small_button(("del", i), t("build.delete"), only);
        if only {
            del = m.hint(del, t("build.onlyOne"), cx);
        } else {
            let name = l.name.clone();
            del = del.on_click(cx.listener(move |m, _, _, cx| {
                m.ask(tf("build.confirmDelete", &[("name", &name)]), move |m, _, cx| {
                    if let Err(e) = core::delete_loadout(&m.shell, i) {
                        m.ed.list_err = e;
                    }
                    cx.notify();
                }, cx);
            }));
        }
        d = d.child(
            panel(div())
                .when(l.active, |d| d.border_color(c(ALLOC)).bg(ca(ALLOC_BG)))
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(4.))
                .pr(px(10.))
                .py(px(6.))
                .mb(px(8.))
                .child(use_)
                .when(l.active, |d| d.child(div().px(px(8.)).text_size(px(11.5)).font_weight(FontWeight::BOLD).text_color(c(ALLOC)).child(t("nav.following").to_uppercase())))
                .child(edit)
                .child(copy)
                .child(code)
                .child(del),
        );
    }
    if !m.ed.code_note.is_empty() {
        d = d.child(hint_text(m.ed.code_note.clone()).mb(px(8.)));
    }
    d = d.child(err(&m.ed.list_err));
    form(d, "loList", m)
}

fn editor(m: &mut Main, cx: &mut Context<Main>) -> impl IntoElement {
    let (mode, _) = m.ed.mode.unwrap_or((Mode::New, 0));
    let title = match mode {
        Mode::Edit => tf("build.editTitle", &[("name", &m.ed.name.read(cx).text())]),
        Mode::Copy => t("build.duplicateTitle"),
        Mode::New => t("build.newLoadout"),
    };
    let top = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .mb(px(16.))
        .child(small_button("loBack", format!("‹ {}", t("build.loadouts")), false).on_click(cx.listener(|m, _, _, cx| m.leave_editor(cx))))
        .child(display(div(), 21.).flex_1().child(title));
    let name = fieldset(div().child(label(t("build.name"))).child(m.ed.name.clone()));
    m.ed.name.update(cx, |i, _| i.set_placeholder(t("build.namePlaceholder")));
    let loading = m.ed.loading;
    let input = fieldset(
        div()
            .child(label(t("build.input")))
            .child(m.ed.input.clone())
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .mt(px(8.))
                    .child(small_button("load", t("build.load"), loading).on_click(cx.listener(|m, _, window, cx| m.load(window, cx))))
                    .child(div().text_color(c(DIM)).text_size(px(14.)).child(m.ed.loaded.clone())),
            )
            .child(err(&m.ed.load_err)),
    );
    // the spec, the Character and the Seed: usable once a build is loaded
    let spec = m.ed.specs.get(m.ed.spec.read(cx).selected).cloned();
    let seed = m.ed.seed;
    let can_keep = m.can_keep(cx);
    let order = m.ed.order.clone();
    let n = num(m, &m.ed.taken, cx).min(order.len());
    let taken_hint = if n == 0 {
        tf("build.takenNone", &[("first", &order.first().cloned().unwrap_or("—".into()))])
    } else if n == order.len() {
        t("build.takenAll")
    } else {
        tf("build.takenUpTo", &[("last", &order[n - 1]), ("next", &order[n])])
    };
    let hand_opacity = if seed == Seed::Hand { 1. } else { 0.45 };
    let chars_shown = !m.ed.chars.is_empty();
    let found = m.ed.found.clone();
    let finding = m.ed.finding;
    let current_only = m.ed.current_only;
    let unlinked = m.ed.unlinked;
    let no_link = checkbox("noLink", unlinked, div().text_size(px(14.5)).child(t("build.noLink"))).mt(px(16.)).on_click(cx.listener(|m, _, _, cx| {
        m.ed.unlinked = !m.ed.unlinked;
        m.ed.draft = true;
        m.ed.save_err.clear();
        m.keep_choice(true, cx);
        cx.notify();
    }));
    let mut pick = div().child(label(t("build.spec"))).child(m.ed.spec.clone()).child(no_link);
    if unlinked {
        pick = pick.child(hint_text(t("build.noLinkHint")).mt(px(6.)).ml(px(24.)));
    } else {
        pick = pick
        .child(label(t("build.account")).mt(px(16.)))
        .child(div().flex().gap(px(8.)).items_center().child(div().flex_1().child(m.ed.account.clone())).child(small_button("find", t("build.find"), finding).on_click(cx.listener(|m, _, _, cx| m.find(cx)))))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .items_center()
                .mt(px(8.))
                .child(div().flex_1().text_size(px(14.)).text_color(if found.1 { c(REFUND) } else { c(DIM) }).child(found.0))
                .child(checkbox("currentOnly", current_only, div().text_size(px(14.5)).child(t("build.currentOnly"))).on_click(cx.listener(|m, _, _, cx| {
                    m.ed.current_only = !m.ed.current_only;
                    let on = m.ed.current_only;
                    prefs::update(|p| p.current_only = on);
                    if !m.ed.chars.is_empty() {
                        m.show_chars(cx);
                    }
                    cx.notify();
                }))),
        )
        .child(label(t("build.character")).mt(px(16.)))
        .child(if chars_shown { m.ed.char_pick.clone().into_any_element() } else { m.ed.character.clone().into_any_element() });
    }
    pick = pick.child(label(t("build.seed")).mt(px(16.)));
    if can_keep && !unlinked {
        pick = pick.child(radio("seedKeep", seed == Seed::Keep, div().text_size(px(14.5)).child(t("build.seedKeep"))).mt(px(10.)).on_click(cx.listener(|m, _, _, cx| m.set_seed(Seed::Keep, cx))));
    }
    // unlinked, by hand is the only way: no radio buttons, only the counts
    let indent = if unlinked { 0. } else { 24. };
    if !unlinked {
        pick = pick
            .child(radio("seedImport", seed == Seed::Import, div().text_size(px(14.5)).child(t("build.seedImport"))).mt(px(10.)).on_click(cx.listener(|m, _, _, cx| m.set_seed(Seed::Import, cx))))
            .child(radio("seedHand", seed == Seed::Hand, div().text_size(px(14.5)).child(t("build.seedHand"))).mt(px(10.)).on_click(cx.listener(|m, _, _, cx| m.set_seed(Seed::Hand, cx))));
    }
    pick = pick
        .child(div().flex().gap(px(8.)).items_center().mt(px(8.)).ml(px(indent)).child(div().w(px(90.)).flex_none().child(m.ed.taken.clone())).child(hint_text(taken_hint).opacity(hand_opacity)));
    if let Some(s) = spec.as_ref().filter(|s| s.ascendancy.is_some()) {
        let h = tf("build.ascOf", &[("total", &s.asc_points), ("name", &s.ascendancy.clone().unwrap_or_default())]);
        pick = pick.child(div().flex().gap(px(8.)).items_center().mt(px(8.)).ml(px(indent)).child(div().w(px(90.)).flex_none().child(m.ed.asc_taken.clone())).child(hint_text(h).opacity(hand_opacity)));
    }
    let picked = m.ed.picked;
    let pick = fieldset(pick).when(!picked, |d| d.opacity(0.45).occlude());
    let saving = m.ed.saving;
    let save_label = match saving {
        Some(true) => t("build.importing"),
        _ => t("common.save"),
    };
    let actions = div()
        .flex()
        .justify_end()
        .gap(px(8.))
        .items_center()
        .child(err(&m.ed.save_err).flex_1().mt(px(0.)))
        .child(button("loCancel", t("common.cancel"), true, false).on_click(cx.listener(|m, _, _, cx| m.leave_editor(cx))))
        .child(button("save", save_label, false, !picked || saving.is_some()).when(picked && saving.is_none(), |b| b.on_click(cx.listener(|m, _, window, cx| m.save(window, cx)))));
    let _ = Section::Build;
    form(div().child(top).child(name).child(input).child(pick).child(actions), "loEdit", m)
}

/// Adds the Loadout in the pasted code, off the UI thread (a linked Build is fetched).
fn import_code(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) {
    let code = m.ed.code.read(cx).text();
    if code.trim().is_empty() {
        return;
    }
    m.ed.code_busy = true;
    m.ed.code_msg = (String::new(), false);
    let shell = m.shell.clone();
    let task = cx.background_executor().spawn(async move { core::import_loadout_code(&shell, &code) });
    cx.spawn_in(window, async move |this, cx| {
        let got = task.await;
        let _ = this.update(cx, |m, cx| {
            m.ed.code_busy = false;
            match got {
                Ok(name) => {
                    m.ed.code_msg = (tf("build.importedCode", &[("name", &name)]), false);
                    m.ed.code.update(cx, |i, cx| i.set("", cx));
                }
                Err(e) => m.ed.code_msg = (e, true),
            }
            cx.notify();
        });
    })
    .detach();
    cx.notify();
}
