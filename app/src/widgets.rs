// The form controls GPUI doesn't have: a one-line text field, a drop-down, check boxes and radio
// buttons, and the two kinds of button. Styled after the old pages' fields and buttons.
use crate::theme::*;
use gpui::{
    actions, anchored, deferred, div, fill, point, prelude::*, px, relative, size, App, Bounds, ClipboardItem, Context, CursorStyle,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Stateful,
    Style, TextRun, UTF16Selection, Window,
};
use std::{ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

actions!(text_input, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, Copy, Enter]);

pub fn bind_keys(cx: &mut App) {
    #[cfg(target_os = "macos")]
    let k = |s: &'static str| -> &'static str { Box::leak(s.replacen("mod", "cmd", 1).into_boxed_str()) };
    #[cfg(not(target_os = "macos"))]
    let k = |s: &'static str| -> &'static str { Box::leak(s.replacen("mod", "ctrl", 1).into_boxed_str()) };
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("TextInput")),
        KeyBinding::new("delete", Delete, Some("TextInput")),
        KeyBinding::new("left", Left, Some("TextInput")),
        KeyBinding::new("right", Right, Some("TextInput")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
        KeyBinding::new(k("mod-a"), SelectAll, Some("TextInput")),
        KeyBinding::new(k("mod-v"), Paste, Some("TextInput")),
        KeyBinding::new(k("mod-c"), Copy, Some("TextInput")),
        KeyBinding::new(k("mod-x"), Cut, Some("TextInput")),
        KeyBinding::new("home", Home, Some("TextInput")),
        KeyBinding::new("end", End, Some("TextInput")),
        KeyBinding::new("enter", Enter, Some("TextInput")),
    ]);
}

type Callback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

pub struct TextInput {
    focus: FocusHandle,
    pub content: SharedString,
    placeholder: SharedString,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    /// digits only
    numeric: bool,
    mono: bool,
    on_change: Option<Callback>,
    on_enter: Option<Callback>,
    on_focus: Option<Callback>,
    was_focused: bool,
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, placeholder: impl Into<SharedString>) -> Self {
        TextInput {
            focus: cx.focus_handle(),
            content: "".into(),
            placeholder: placeholder.into(),
            selected: 0..0,
            reversed: false,
            marked: None,
            last_layout: None,
            last_bounds: None,
            selecting: false,
            numeric: false,
            mono: false,
            on_change: None,
            on_enter: None,
            on_focus: None,
            was_focused: false,
        }
    }
    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn on_change(&mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.on_change = Some(Rc::new(f));
    }
    pub fn on_enter(&mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.on_enter = Some(Rc::new(f));
    }
    pub fn on_focus(&mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.on_focus = Some(Rc::new(f));
    }
    pub fn set_placeholder(&mut self, p: impl Into<SharedString>) {
        self.placeholder = p.into();
    }
    /// Sets the text without telling `on_change` (the app filling the field in).
    pub fn set(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text: SharedString = text.into();
        if text == self.content {
            return;
        }
        self.content = text;
        self.selected = self.content.len()..self.content.len();
        self.marked = None;
        cx.notify();
    }
    pub fn text(&self) -> String {
        self.content.to_string()
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }
    pub fn select_all_text(&mut self, cx: &mut Context<Self>) {
        self.selected = 0..self.content.len();
        cx.notify();
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.on_change.clone() {
            let text = self.content.to_string();
            cx.defer_in(window, move |_, window, cx| f(&text, window, cx));
        }
        cx.notify();
    }
    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.prev(self.cursor()) } else { self.selected.start };
        self.move_to(to, cx);
    }
    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.next(self.selected.end) } else { self.selected.end };
        self.move_to(to, cx);
    }
    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.prev(self.cursor()), cx);
    }
    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next(self.cursor()), cx);
    }
    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }
    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }
    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }
    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.on_enter.clone() {
            let text = self.content.to_string();
            cx.defer_in(window, move |_, window, cx| f(&text, window, cx));
        }
    }
    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            let prev = self.prev(self.cursor());
            if prev == self.cursor() {
                return;
            }
            self.select_to(prev, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            let next = self.next(self.cursor());
            if next == self.cursor() {
                return;
            }
            self.select_to(next, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selecting = true;
        window.focus(&self.focus, cx);
        let at = self.index_at(e.position);
        if e.modifiers.shift {
            self.select_to(at, cx);
        } else if e.click_count >= 2 {
            self.selected = 0..self.content.len();
            cx.notify();
        } else {
            self.move_to(at, cx)
        }
    }
    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }
    fn mouse_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            self.select_to(self.index_at(e.position), cx);
        }
    }
    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
            let text = text.replace(['\n', '\r'], if self.numeric { "" } else { " " });
            self.replace_text_in_range(None, text.trim(), window, cx);
        }
    }
    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_string()));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_string()));
            self.replace_text_in_range(None, "", window, cx)
        }
    }
    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        cx.notify()
    }
    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }
    fn index_at(&self, p: Point<Pixels>) -> usize {
        let (Some(b), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref()) else { return 0 };
        if self.content.is_empty() || p.y < b.top() {
            return 0;
        }
        if p.y > b.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(p.x - b.left()).min(self.content.len())
    }
    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset
        } else {
            self.selected.end = offset
        };
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        cx.notify()
    }
    fn from16(&self, o: usize) -> usize {
        let (mut u8o, mut u16c) = (0, 0);
        for ch in self.content.chars() {
            if u16c >= o {
                break;
            }
            u16c += ch.len_utf16();
            u8o += ch.len_utf8();
        }
        u8o
    }
    fn to16(&self, o: usize) -> usize {
        let (mut u16o, mut u8c) = (0, 0);
        for ch in self.content.chars() {
            if u8c >= o {
                break;
            }
            u8c += ch.len_utf8();
            u16o += ch.len_utf16();
        }
        u16o
    }
    fn range_to16(&self, r: &Range<usize>) -> Range<usize> {
        self.to16(r.start)..self.to16(r.end)
    }
    fn range_from16(&self, r: &Range<usize>) -> Range<usize> {
        self.from16(r.start)..self.from16(r.end)
    }
    fn prev(&self, o: usize) -> usize {
        self.content.grapheme_indices(true).rev().find_map(|(i, _)| (i < o).then_some(i)).unwrap_or(0)
    }
    fn next(&self, o: usize) -> usize {
        self.content.grapheme_indices(true).find_map(|(i, _)| (i > o).then_some(i)).unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.range_from16(&r);
        actual.replace(self.range_to16(&range));
        Some(self.content[range].to_string())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to16(&self.selected), reversed: self.reversed })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.range_from16(&r);
        self.reversed = false;
        cx.notify();
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range_to16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, window: &mut Window, cx: &mut Context<Self>) {
        let new: String = if self.numeric { new.chars().filter(|c| c.is_ascii_digit()).collect() } else { new.to_string() };
        let range = r.as_ref().map(|r| self.range_from16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        self.content = (self.content[..range.start].to_owned() + &new + &self.content[range.end..]).into();
        self.selected = range.start + new.len()..range.start + new.len();
        self.reversed = false;
        self.marked = None;
        self.changed(window, cx);
    }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, sel: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let range = r.as_ref().map(|r| self.range_from16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        self.content = (self.content[..range.start].to_owned() + new + &self.content[range.end..]).into();
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        let start16 = self.to16(range.start);
        let len16 = new.encode_utf16().count();
        self.selected = sel
            .map(|s| self.range_from16(&(start16 + s.start.min(len16)..start16 + s.end.min(len16))))
            .unwrap_or_else(|| range.start + new.len()..range.start + new.len());
        self.reversed = false;
        self.changed(window, cx);
    }
    fn bounds_for_range(&mut self, r: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        let range = self.range_from16(&r);
        Some(Bounds::from_corners(point(bounds.left() + line.x_for_index(range.start), bounds.top()), point(bounds.left() + line.x_for_index(range.end), bounds.bottom())))
    }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let lp = self.last_bounds?.localize(&p)?;
        let line = self.last_layout.as_ref()?;
        Some(self.to16(line.closest_index_for_x(lp.x)))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct Prepaint {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll: Pixels,
}


impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Prepaint {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let style = window.text_style();
        let (text, color) = if content.is_empty() { (input.placeholder.clone(), c(PLAN)) } else { (content, style.color) };
        let run = TextRun { len: text.len(), font: style.font(), color, background_color: None, underline: None, strikethrough: None };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(text, font_size, &[run], None);
        let shown = !input.content.is_empty();
        let cursor_x = if shown { line.x_for_index(input.cursor()) } else { px(0.) };
        // keep the cursor in view in a field narrower than its text
        let width = bounds.size.width;
        let scroll = if cursor_x > width - px(4.) { cursor_x - width + px(4.) } else { px(0.) };
        let (selection, cursor) = if input.selected.is_empty() || !shown {
            (None, Some(fill(Bounds::new(point(bounds.left() + cursor_x - scroll, bounds.top()), size(px(1.5), bounds.size.height)), c(ALLOC))))
        } else {
            let a = line.x_for_index(input.selected.start) - scroll;
            let b = line.x_for_index(input.selected.end) - scroll;
            (Some(fill(Bounds::from_corners(point(bounds.left() + a, bounds.top()), point(bounds.left() + b, bounds.bottom())), rgba_of(ALLOC, 0.35))), None)
        };
        Prepaint { line: Some(line), cursor, selection, scroll }
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), pre: &mut Prepaint, window: &mut Window, cx: &mut App) {
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.input.clone()), cx);
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            if let Some(s) = pre.selection.take() {
                window.paint_quad(s)
            }
            let line = pre.line.take().unwrap();
            let _ = line.paint(point(bounds.origin.x - pre.scroll, bounds.origin.y), window.line_height(), gpui::TextAlign::Left, None, window, cx);
            if focus.is_focused(window) {
                if let Some(c) = pre.cursor.take() {
                    window.paint_quad(c);
                }
            }
            let origin = point(bounds.origin.x - pre.scroll, bounds.origin.y);
            self.input.update(cx, |i, _| {
                i.last_layout = Some(line);
                i.last_bounds = Some(Bounds::new(origin, bounds.size));
            });
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        if focused && !self.was_focused {
            if let Some(f) = self.on_focus.clone() {
                let text = self.content.to_string();
                cx.defer_in(window, move |_, window, cx| f(&text, window, cx));
            }
        }
        self.was_focused = focused;
        let d = div()
            .key_context("TextInput")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .w_full()
            .px(px(10.))
            .py(px(7.))
            .bg(c(SCENE))
            .rounded(px(6.))
            .border_1()
            .border_color(if focused { c(ALLOC) } else { c(LINE) })
            .text_color(c(INK))
            .line_height(px(20.))
            .text_size(px(if self.mono { 12.5 } else { 15. }))
            .hover(|s| s.border_color(c(0x8a785b)));
        let d = if self.mono { d.font_family(MONO) } else { d.font_family(BODY) };
        d.child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A drop-down: the picked option on a field-styled button, the list below it while open.
pub struct Select {
    pub options: Vec<SharedString>,
    pub selected: usize,
    open: bool,
    pub small: bool,
    on_change: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    id: SharedString,
}

impl Select {
    pub fn new(id: &str) -> Self {
        Select { options: Vec::new(), selected: 0, open: false, small: true, on_change: None, id: id.to_string().into() }
    }
    pub fn on_change(&mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) {
        self.on_change = Some(Rc::new(f));
    }
    pub fn set(&mut self, options: Vec<String>, selected: usize, cx: &mut Context<Self>) {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        if options != self.options || selected != self.selected {
            self.options = options;
            self.selected = selected;
            cx.notify();
        }
    }
}

impl Render for Select {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.options.get(self.selected).cloned().unwrap_or_default();
        let (py, size) = if self.small { (5., 13.5) } else { (8., 15.) };
        let mut root = div().relative().flex_none().child(
            div()
                .id(ElementId::Name(self.id.clone()))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(py))
                .bg(c(SCENE))
                .rounded(px(6.))
                .border_1()
                .border_color(if self.open { c(ALLOC) } else { c(LINE) })
                .hover(|s| s.border_color(c(0x8a785b)))
                .text_size(px(size))
                .text_color(c(INK))
                .cursor_pointer()
                .child(div().flex_1().min_w_0().truncate().child(label))
                .child(div().text_color(c(DIM)).text_size(px(10.)).child("▼"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open = !this.open;
                    cx.notify();
                })),
        );
        if self.open {
            let list = div()
                .id(ElementId::Name(format!("{}-list", self.id).into()))
                .occlude()
                .min_w(px(180.))
                .max_h(px(360.))
                .overflow_y_scroll()
                .py(px(4.))
                .bg(c(CARD))
                .border_1()
                .border_color(c(PANEL_EDGE))
                .rounded(px(6.))
                .shadow_lg()
                .children(self.options.iter().enumerate().map(|(i, o)| {
                    let on = i == self.selected;
                    div()
                        .id(i)
                        .px(px(12.))
                        .py(px(5.))
                        .text_size(px(size))
                        .whitespace_nowrap()
                        .text_color(if on { c(ALLOC) } else { c(INK) })
                        .when(on, |d| d.bg(ca(ALLOC_BG)))
                        .hover(|s| s.bg(c(SCENE2)))
                        .cursor_pointer()
                        .child(o.clone())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open = false;
                            if this.selected != i {
                                this.selected = i;
                                if let Some(f) = this.on_change.clone() {
                                    cx.defer_in(window, move |_, w, cx| f(i, w, cx));
                                }
                            }
                            cx.notify();
                        }))
                }))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = false;
                    cx.notify();
                }));
            root = root.child(deferred(anchored().snap_to_window_with_margin(px(8.)).child(div().mt(px(4.)).child(list))).with_priority(2));
        }
        root
    }
}

/// The primary button (gold), or `ghost` (outlined).
pub fn button(id: impl Into<ElementId>, label: impl IntoElement, ghost: bool, disabled: bool) -> Stateful<gpui::Div> {
    let b = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(16.))
        .py(px(8.))
        .rounded(px(6.))
        .text_size(px(14.))
        .font_weight(gpui::FontWeight::BOLD)
        .whitespace_nowrap()
        .child(label);
    let b = if ghost {
        b.text_color(c(ALLOC)).border_1().border_color(rgba_of(ALLOC, 0.7)).when(!disabled, |b| b.hover(|s| s.bg(ca(ALLOC_BG)).border_color(c(ALLOC))))
    } else {
        b.bg(c(ALLOC)).text_color(c(SCENE)).when(!disabled, |b| b.hover(|s| s.bg(c(0xe6c46e))))
    };
    if disabled {
        b.opacity(0.45)
    } else {
        b.cursor_pointer()
    }
}

/// A small ghost button.
pub fn small_button(id: impl Into<ElementId>, label: impl IntoElement, disabled: bool) -> Stateful<gpui::Div> {
    button(id, label, true, disabled).px(px(12.)).py(px(5.)).text_size(px(13.))
}

/// A check box with its label.
pub fn checkbox(id: impl Into<ElementId>, on: bool, label: impl IntoElement) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded(px(3.))
                .border_1()
                .border_color(if on { c(ALLOC) } else { c(LINE) })
                .bg(if on { c(ALLOC) } else { c(SCENE) })
                .flex()
                .items_center()
                .justify_center()
                .when(on, |d| d.child(crate::icons::icon(crate::icons::Icon::Check, 12., c(SCENE)))),
        )
        .child(label)
}

/// A radio button with its label.
pub fn radio(id: impl Into<ElementId>, on: bool, label: impl IntoElement) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(if on { c(ALLOC) } else { c(LINE) })
                .bg(c(SCENE))
                .flex()
                .items_center()
                .justify_center()
                .when(on, |d| d.child(div().size(px(8.)).rounded_full().bg(c(ALLOC)))),
        )
        .child(label)
}
