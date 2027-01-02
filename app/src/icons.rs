// Drawn icons for states and Guide fragments, so they look the same on every system: font glyphs
// such as ⛓ and ⛬ are missing from some system fonts. One 1.6px stroke on a 16px grid, tinted
// with the text colour. Decorative: the word beside each one carries the meaning.
use gpui::{px, svg, Hsla, Styled, Svg};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Check,
    Plus,
    Minus,
    Ring,
    Unlink,
    Kill,
    Quest,
    Waypoint,
    Logout,
    Portal,
    Trial,
    Clock,
    Crafting,
    Fit,
    Wrench,
    Gear,
    Warn,
    Pause,
    Glyph,
    Skull,
}

fn body(icon: Icon) -> &'static str {
    match icon {
        Icon::Check => r#"<path d="M3 8.5 6.4 12 13 4.5"/>"#,
        Icon::Plus => r#"<path d="M8 3v10M3 8h10"/>"#,
        Icon::Minus => r#"<path d="M3 8h10"/>"#,
        Icon::Ring => r#"<circle cx="8" cy="8" r="4.5"/>"#,
        Icon::Unlink => r#"<path d="M6.5 4.5 5.3 3.3a2.6 2.6 0 0 0-3.7 3.7l1.9 1.9a2.6 2.6 0 0 0 3 .5"/><path d="M9.5 11.5l1.2 1.2a2.6 2.6 0 0 0 3.7-3.7l-1.9-1.9a2.6 2.6 0 0 0-3-.5"/><path d="M10.5 2.5v1.5M13.5 5.5H12M5.5 13.5V12M2.5 10.5H4"/>"#,
        Icon::Kill => r#"<path d="M2.5 2.5 10 10M10 13.5l3.5-3.5M11.5 11.5 14 14"/><path d="M13.5 2.5 6 10M6 13.5 2.5 10M4.5 11.5 2 14"/>"#,
        Icon::Quest => r#"<path d="M8 1.8 14.2 8 8 14.2 1.8 8z"/>"#,
        Icon::Waypoint => r#"<rect x="2.5" y="2.5" width="11" height="11" rx="1.5"/><path d="M5.5 5.5h5v5M10.5 5.5l-5 5"/>"#,
        Icon::Logout => r#"<path d="M8 2.5v6M4.4 4.6a5 5 0 1 0 7.2 0"/>"#,
        Icon::Portal => r#"<ellipse cx="8" cy="8" rx="4" ry="6"/><ellipse cx="8" cy="8" rx="1.6" ry="3"/>"#,
        Icon::Trial => r#"<path d="M2.5 13.5h11M4 13.5v-7M12 13.5v-7M8 13.5v-7M2.5 6.5 8 2.5l5.5 4z"/>"#,
        Icon::Clock => r#"<circle cx="8" cy="9" r="5"/><path d="M8 9V6.5M6.5 2h3M8 2v2"/>"#,
        Icon::Crafting => r#"<path d="M9.5 2.5 13.5 6.5 11.5 8.5 7.5 4.5z"/><path d="M8.5 7.5 2.5 13.5"/>"#,
        Icon::Fit => r#"<path d="M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10"/>"#,
        Icon::Wrench => r#"<path d="M10 2.5a3.5 3.5 0 0 0-3.3 4.6L2.5 11.3v2.2h2.2l4.2-4.2A3.5 3.5 0 1 0 10 2.5z"/>"#,
        Icon::Gear => r#"<circle cx="8" cy="8" r="2.2"/><path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6l1.4 1.4M11 11l1.4 1.4M3.6 12.4 5 11M11 5l1.4-1.4"/>"#,
        Icon::Warn => r##"<path d="M8 1.6 14.7 13.9H1.3z"/><path d="M8 6.1v3.7"/><circle cx="8" cy="11.9" r=".5" fill="#000"/>"##,
        Icon::Pause => r##"<rect x="3.3" y="2.7" width="3.3" height="10.6" rx=".7" fill="#000" stroke="none"/><rect x="9.3" y="2.7" width="3.3" height="10.6" rx=".7" fill="#000" stroke="none"/>"##,
        Icon::Glyph => r#"<rect x="3" y="3" width="10" height="10" rx="1.5"/><path d="M6 8h4M8 6v4"/>"#,
        Icon::Skull => r##"<path d="M8 2a5 5 0 0 0-5 5c0 1.7.8 2.9 2 3.6v2.9h6v-2.9c1.2-.7 2-1.9 2-3.6a5 5 0 0 0-5-5z"/><circle cx="6" cy="7.6" r="1.1" fill="#000" stroke="none"/><circle cx="10" cy="7.6" r="1.1" fill="#000" stroke="none"/><path d="M8 13.5v-1.6"/>"##,
    }
}

fn data(icon: Icon) -> &'static [u8] {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<Icon, &'static [u8]>>> = OnceLock::new();
    let mut map = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    map.entry(icon)
        .or_insert_with(|| {
            let s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="-1 -1 18 18" fill="none" stroke="#000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
                body(icon)
            );
            Box::leak(s.into_bytes().into_boxed_slice())
        })
}

/// The icon, `size` px square, in `color`.
pub fn icon(icon: Icon, size: f32, color: Hsla) -> Svg {
    svg().data(data(icon)).size(px(size)).flex_none().text_color(color)
}

