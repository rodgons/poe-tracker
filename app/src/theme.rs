// The app's shared look: Path of Exile's palette and the bundled type (ui/theme.css before the
// GPUI rewrite). The hues are the game's own; the tones are set for reading: secondary text
// clears 4.5:1 on the darkest surfaces, and control borders clear 3:1.
use gpui::{linear_color_stop, linear_gradient, px, rgb, rgba, App, Background, Div, FontWeight, Hsla, Rgba, Styled};

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}
pub fn ca(hex: u32) -> Hsla {
    rgba(hex).into()
}

pub const SCENE: u32 = 0x0b0a08;
pub const SCENE2: u32 = 0x1c1914;
pub const CARD: u32 = 0x15130f;
/// body text, 14:1
pub const INK: u32 = 0xe6dcc8;
/// secondary text, 9:1
pub const DIM: u32 = 0xbcb197;
/// tertiary text and later points, 6:1
pub const PLAN: u32 = 0xa29785;
/// tracks and quiet rules: never text
pub const FAINT: u32 = 0x554a3b;
/// control borders: fields, ghost buttons at rest
pub const LINE: u32 = 0x73644d;
/// card borders
pub const EDGE: u32 = 0x463c2f;
/// the tree's unchosen points
pub const OTHER: u32 = 0x2a251e;
pub const ALLOC: u32 = 0xd9b45a;
pub const NEXT: u32 = 0x8888ff;
pub const REFUND: u32 = 0xe8574b;
pub const KILL: u32 = 0xe09a4f;
pub const UNLINKED: u32 = 0xe09a4f;
pub const ITEM: u32 = 0xc9b98f;
pub const OK: u32 = 0x7fbf6a;
// tints for state surfaces, from the same hues (RRGGBBAA)
pub const ALLOC_BG: u32 = 0xd9b45a1c;
pub const NEXT_BG: u32 = 0x8888ff21;
pub const REFUND_BG: u32 = 0xe8574b21;
pub const UNLINKED_BG: u32 = 0xe09a4f21;
// the game's item text
pub const INORMAL: u32 = 0xc8c8c8;
pub const IRARE: u32 = 0xffff77;
pub const IUNIQUE: u32 = 0xcf7a3c;
pub const IMOD: u32 = 0x8888ff;
pub const ICRAFT: u32 = 0xb4b4ff;
pub const IFRAC: u32 = 0xb3a170;
// the shared panel: a game-panel frame, bronze outside, a dark double rule inside
pub const PANEL_EDGE: u32 = 0x5a4a33;
pub const PANEL_RULE: u32 = 0x3a3022;

pub const DISPLAY: &str = "Cinzel";
pub const BODY: &str = "Source Sans 3";
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(target_os = "linux")]
pub const MONO: &str = "DejaVu Sans Mono";

pub fn panel_bg() -> Background {
    linear_gradient(180., linear_color_stop(c(0x17140f), 0.), linear_color_stop(c(0x110f0b), 1.))
}

/// A vertical gradient between two colours.
pub fn gradient(top: u32, bottom: u32) -> Background {
    linear_gradient(180., linear_color_stop(c(top), 0.), linear_color_stop(c(bottom), 1.))
}

/// A framed card: the game-panel look shared by the sections' cards and fieldsets.
pub fn panel(d: Div) -> Div {
    d.bg(panel_bg()).border_1().border_color(c(PANEL_EDGE)).rounded(px(4.))
}

/// Cinzel gold, for what a page or card is.
pub fn display(d: Div, size: f32) -> Div {
    d.font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(size)).text_color(c(ALLOC))
}

pub fn rgba_of(hex: u32, alpha: f32) -> Hsla {
    let mut h: Hsla = Rgba::from(rgb(hex)).into();
    h.a = alpha;
    h
}

const FONTS: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/SourceSans3-Regular.ttf"),
    include_bytes!("../assets/fonts/SourceSans3-Medium.ttf"),
    include_bytes!("../assets/fonts/SourceSans3-SemiBold.ttf"),
    include_bytes!("../assets/fonts/SourceSans3-Bold.ttf"),
    include_bytes!("../assets/fonts/SourceSans3-Italic.ttf"),
    include_bytes!("../assets/fonts/Cinzel-Regular.ttf"),
    include_bytes!("../assets/fonts/Cinzel-Bold.ttf"),
];

/// Cinzel and Source Sans 3 (SIL Open Font License 1.1), bundled so the app looks the same offline.
pub fn load_fonts(cx: &App) {
    let fonts = FONTS.iter().map(|f| std::borrow::Cow::Borrowed(*f)).collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("couldn't load the bundled fonts: {e}");
    }
}
