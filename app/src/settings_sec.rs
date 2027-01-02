// Settings: each change saves straight away. The Language, how many Next points to number, the
// Client.txt followed, the Run timer and the key binds.
use crate::build_sec::form;
use crate::main_window::Main;
use crate::text::t;
use crate::theme::*;
use crate::widgets::{checkbox, small_button};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight, Keystroke, PathPromptOptions, Window};
use poe_tracker_core::app::{self as core, Setup};
use poe_tracker_core::keys::{Bind, Binds};
use std::time::Duration;

const ACTIONS: [&str; 10] = ["toggle", "gem_toggle", "guide_toggle", "zoom_in", "zoom_out", "zoom_whole", "pan_left", "pan_right", "pan_up", "pan_down"];

fn bind_of<'a>(b: &'a Binds, id: &str) -> &'a Bind {
    match id {
        "gem_toggle" => &b.gem_toggle,
        "guide_toggle" => &b.guide_toggle,
        "zoom_in" => &b.zoom_in,
        "zoom_out" => &b.zoom_out,
        "zoom_whole" => &b.zoom_whole,
        "pan_left" => &b.pan_left,
        "pan_right" => &b.pan_right,
        "pan_up" => &b.pan_up,
        "pan_down" => &b.pan_down,
        _ => &b.toggle,
    }
}

fn bind_mut<'a>(b: &'a mut Binds, id: &str) -> &'a mut Bind {
    match id {
        "gem_toggle" => &mut b.gem_toggle,
        "guide_toggle" => &mut b.guide_toggle,
        "zoom_in" => &mut b.zoom_in,
        "zoom_out" => &mut b.zoom_out,
        "zoom_whole" => &mut b.zoom_whole,
        "pan_left" => &mut b.pan_left,
        "pan_right" => &mut b.pan_right,
        "pan_up" => &mut b.pan_up,
        "pan_down" => &mut b.pan_down,
        _ => &mut b.toggle,
    }
}

/// Names a key bind for people: "⌥P" on macOS, "Alt+P" elsewhere.
pub fn key_label(b: &Bind) -> String {
    let name = |code: &str| -> String {
        let named = match code {
            "Escape" => "Esc",
            "Equal" => "=",
            "Minus" => "−",
            "Space" => "Space",
            "Enter" => "Enter",
            "Backspace" => "⌫",
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "ArrowUp" => "↑",
            "ArrowDown" => "↓",
            "BracketLeft" => "[",
            "BracketRight" => "]",
            "Backquote" => "`",
            "Semicolon" => ";",
            "Quote" => "'",
            "Backslash" => "\\",
            "Comma" => ",",
            "Period" => ".",
            "Slash" => "/",
            "NumpadAdd" => "Num +",
            "NumpadSubtract" => "Num −",
            "NumpadMultiply" => "Num *",
            "NumpadDivide" => "Num /",
            "NumpadEnter" => "Num Enter",
            "NumpadDecimal" => "Num .",
            _ => "",
        };
        if !named.is_empty() {
            return named.into();
        }
        let s = code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")).unwrap_or(code);
        match s.strip_prefix("Numpad") {
            Some(n) => format!("Num {n}"),
            None => s.to_string(),
        }
    };
    let mods = if cfg!(target_os = "macos") {
        [(b.ctrl, "⌃"), (b.alt, "⌥"), (b.shift, "⇧"), (b.meta, "⌘")].iter().filter(|(on, _)| *on).map(|(_, s)| *s).collect::<String>()
    } else {
        [(b.ctrl, "Ctrl+"), (b.alt, "Alt+"), (b.shift, "Shift+"), (b.meta, "Win+")].iter().filter(|(on, _)| *on).map(|(_, s)| *s).collect::<String>()
    };
    mods + &name(&b.code)
}

/// GPUI's key name as the web's KeyboardEvent.code names the key, which the binds keep.
pub fn web_code(key: &str) -> Option<String> {
    let k = key.to_lowercase();
    Some(match k.as_str() {
        "left" => "ArrowLeft".into(),
        "right" => "ArrowRight".into(),
        "up" => "ArrowUp".into(),
        "down" => "ArrowDown".into(),
        "escape" => "Escape".into(),
        "enter" => "Enter".into(),
        "space" => "Space".into(),
        "backspace" => "Backspace".into(),
        "tab" => "Tab".into(),
        "delete" => "Delete".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "insert" => "Insert".into(),
        "=" | "+" => "Equal".into(),
        "-" | "_" => "Minus".into(),
        "[" | "{" => "BracketLeft".into(),
        "]" | "}" => "BracketRight".into(),
        "`" | "~" => "Backquote".into(),
        ";" | ":" => "Semicolon".into(),
        "'" | "\"" => "Quote".into(),
        "\\" | "|" => "Backslash".into(),
        "," | "<" => "Comma".into(),
        "." | ">" => "Period".into(),
        "/" | "?" => "Slash".into(),
        "shift" | "control" | "alt" | "platform" | "cmd" | "ctrl" | "function" | "fn" => return None,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase() => format!("Key{}", s.to_uppercase()),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => format!("Digit{s}"),
        s if s.starts_with('f') && s[1..].parse::<u8>().is_ok() => s.to_uppercase(),
        _ => return None,
    })
}

pub fn wire(m: &mut Main, cx: &mut Context<Main>) {
    let w = m.weak.clone();
    m.points.update(cx, |i, _| {
        i.on_change(move |text, window, cx| {
            let text = text.to_string();
            let _ = w.update(cx, |m, cx| m.points_changed(text, window, cx));
        })
    });
}

/// What Settings shows from the saved setup (unless a field is being typed in).
pub fn show_setup(m: &mut Main, s: &Setup, cx: &mut Context<Main>) {
    if m.points_task.is_none() {
        let p = s.points.to_string();
        m.points.update(cx, |i, cx| i.set(p, cx));
    }
}

impl Main {
    fn points_changed(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        // saved once the typing stops
        self.points_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |m, cx| {
                m.points_task = None;
                let Ok(n) = text.trim().parse::<usize>() else { return };
                if n == 0 {
                    return;
                }
                match core::set_points(&m.shell, n) {
                    Ok(n) => {
                        m.points.update(cx, |i, cx| i.set(n.to_string(), cx));
                        m.flash("points", t("settings.saved"), cx);
                    }
                    Err(e) => m.flash("points", e, cx),
                }
            });
        }));
    }
}

pub fn choose_log(m: &mut Main, window: &mut Window, cx: &mut Context<Main>) {
    m.log_err.clear();
    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t("msg.findLog").into()) });
    cx.spawn_in(window, async move |this, cx| {
        let Ok(result) = rx.await else { return };
        let _ = this.update(cx, |m, cx| {
            match result {
                Ok(Some(paths)) => {
                    if let Some(p) = paths.into_iter().next() {
                        if let Err(e) = core::set_log_path(&m.shell, p) {
                            m.log_err = e;
                        }
                        m.load_setup(cx);
                    }
                }
                Ok(None) => {}
                Err(e) => m.log_err = e.to_string(),
            }
            cx.notify();
        });
    })
    .detach();
}

/// A key pressed while recording a bind.
pub fn record(m: &mut Main, k: &Keystroke, _: &mut Window, cx: &mut Context<Main>) {
    let Some(id) = m.recording else { return };
    let Some(code) = web_code(&k.key) else { return };
    let mut next = m.binds.clone();
    *bind_mut(&mut next, id) = Bind { code, alt: k.modifiers.alt, ctrl: k.modifiers.control, shift: k.modifiers.shift, meta: k.modifiers.platform };
    m.recording = None;
    match core::set_binds(&m.shell, Some(next)) {
        Ok(b) => m.binds = b,
        Err(e) => m.bind_err = e,
    }
    cx.notify();
}

fn fieldset(d: Div) -> Div {
    panel(div()).p(px(16.)).mb(px(14.)).min_w_0().child(d)
}

fn label(s: String) -> Div {
    div().font_weight(FontWeight::BOLD).text_size(px(14.5)).mb(px(6.)).child(crate::text::rich(&s, None))
}

fn saved(m: &Main, key: &str) -> Div {
    div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(c(OK)).children(m.flash.get(key).map(|(s, _)| s.clone()))
}

pub fn settings(m: &mut Main, cx: &mut Context<Main>) -> AnyElement {
    let lang = fieldset(div().child(label(t("settings.language"))).child(div().flex().gap(px(8.)).items_center().child(div().flex_1().child(m.language_select.clone())).child(saved(m, "language"))));
    let log = m.setup.log_path.clone();
    let points = fieldset(
        div()
            .child(label(t("settings.points")))
            .child(div().flex().gap(px(8.)).items_center().child(div().w(px(90.)).child(m.points.clone())).child(saved(m, "points")))
            .child(label(t("settings.log")).mt(px(16.)))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .child(match &log {
                        Some(p) => div().flex_1().min_w_0().font_family(MONO).text_size(px(12.5)).text_color(c(INK)).child(p.clone()),
                        None => div().flex_1().min_w_0().text_size(px(13.5)).text_color(c(REFUND)).child(t("settings.logMissing")),
                    })
                    .child(small_button("chooseLog", t("settings.choose"), false).on_click(cx.listener(|m, _, window, cx| choose_log(m, window, cx)))),
            )
            .child(div().text_color(c(REFUND)).font_weight(FontWeight::SEMIBOLD).mt(px(4.)).child(m.log_err.clone())),
    );
    let on = m.setup.run_timer;
    let timer = fieldset(
        div().child(label(t("settings.runTimer"))).child(
            div()
                .flex()
                .gap(px(8.))
                .items_center()
                .child(checkbox("runTimer", on, div().font_weight(FontWeight::NORMAL).child(t("settings.runTimerOn"))).on_click(cx.listener(move |m, _, _, cx| {
                    match core::set_run_timer(&m.shell, !on) {
                        Ok(_) => m.flash("runTimer", t("settings.saved"), cx),
                        Err(e) => m.flash("runTimer", e, cx),
                    }
                    m.load_setup(cx);
                    cx.notify();
                })))
                .child(saved(m, "runTimer")),
        ),
    );
    let auto = m.setup.spec_auto;
    let specs = fieldset(
        div()
            .child(label(t("settings.specSwitch")))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .child(checkbox("specAuto", auto, div().font_weight(FontWeight::NORMAL).child(t("settings.specSwitchOn"))).on_click(cx.listener(move |m, _, _, cx| {
                        match core::set_spec_auto(&m.shell, !auto) {
                            Ok(_) => m.flash("specAuto", t("settings.saved"), cx),
                            Err(e) => m.flash("specAuto", e, cx),
                        }
                        m.load_setup(cx);
                        cx.notify();
                    })))
                    .child(saved(m, "specAuto")),
            )
            .child(div().text_color(c(DIM)).text_size(px(14.)).mt(px(6.)).child(t("settings.specSwitchHint"))),
    );
    let mut grid = div().flex().flex_col().gap(px(6.)).mt(px(10.));
    for id in ACTIONS {
        let rec = m.recording == Some(id);
        let text = if rec { t("settings.pressKeys") } else { key_label(bind_of(&m.binds, id)) };
        let b = small_button(id, text, false)
            .min_w(px(140.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(13.5))
            .px(px(10.))
            .py(px(6.))
            .when(rec, |b| b.bg(c(NEXT)).text_color(c(SCENE)).border_color(c(NEXT)))
            .on_click(cx.listener(move |m, _, window, cx| {
                m.recording = if m.recording == Some(id) { None } else { Some(id) };
                m.bind_err.clear();
                window.focus(&m.focus, cx);
                cx.notify();
            }));
        grid = grid.child(div().flex().items_center().justify_between().gap(px(12.)).child(t(&format!("bind.{id}"))).child(b));
    }
    let binds = fieldset(
        div()
            .child(label(t("settings.binds")))
            .child(grid)
            .child(div().text_color(c(DIM)).text_size(px(14.)).mt(px(6.)).child(crate::text::rich(&t("settings.bindsHint"), Some(c(NEXT)))))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .mt(px(8.))
                    .child(small_button("resetBinds", t("settings.resetBinds"), false).on_click(cx.listener(|m, _, _, cx| {
                        m.recording = None;
                        m.bind_err.clear();
                        match core::set_binds(&m.shell, None) {
                            Ok(b) => m.binds = b,
                            Err(e) => m.bind_err = e,
                        }
                        cx.notify();
                    })))
                    .child(div().flex_1().text_color(c(REFUND)).font_weight(FontWeight::SEMIBOLD).child(m.bind_err.clone())),
            ),
    );
    let inner = div().child(display(div(), 21.).mb(px(18.)).child(t("section.settings"))).child(lang).child(points).child(timer).child(specs).child(binds);
    form(inner, "settings", m).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_record_as_web_codes() {
        assert_eq!(web_code("p").as_deref(), Some("KeyP"));
        assert_eq!(web_code("0").as_deref(), Some("Digit0"));
        assert_eq!(web_code("left").as_deref(), Some("ArrowLeft"));
        assert_eq!(web_code("=").as_deref(), Some("Equal"));
        assert_eq!(web_code("shift"), None);
        let b = Bind { code: "KeyP".into(), alt: true, ctrl: false, shift: false, meta: false };
        assert!(key_label(&b).ends_with('P'));
    }
}
