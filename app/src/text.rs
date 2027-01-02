// The app's own text in the player's Language (core::i18n), and the little markup some strings
// carry: <b>…</b> for what to notice, <small>…</small> for an aside, <br> and &amp;.
use gpui::{FontWeight, HighlightStyle, Hsla, SharedString, StyledText};
use poe_tracker_core::i18n;
use std::fmt::Display;

/// `key`'s text with no arguments.
pub fn t(key: &str) -> String {
    i18n::tr(key, &[])
}

/// `key`'s text with each `{name}` filled in; a plural is picked by `count`.
pub fn tf(key: &str, args: &[(&str, &dyn Display)]) -> String {
    i18n::tr(key, args)
}

/// The text with its markup taken out (for a plain label or a tooltip).
pub fn plain(s: &str) -> String {
    parse(s).0
}

/// Markup into plain text and the ranges to set in bold or small.
fn parse(s: &str) -> (String, Vec<(std::ops::Range<usize>, Mark)>) {
    let mut out = String::with_capacity(s.len());
    let mut marks = Vec::new();
    let mut open: Vec<(Mark, usize)> = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find(['<', '&']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with('&') {
            let end = rest.find(';').filter(|e| *e < 8);
            let (rep, len) = match end.map(|e| &rest[..=e]) {
                Some("&amp;") => ("&", 5),
                Some("&lt;") => ("<", 4),
                Some("&gt;") => (">", 4),
                Some("&quot;") => ("\"", 6),
                _ => ("&", 1),
            };
            out.push_str(rep);
            rest = &rest[len..];
            continue;
        }
        let Some(end) = rest.find('>') else {
            out.push_str(rest);
            rest = "";
            break;
        };
        let tag = rest[1..end].trim();
        rest = &rest[end + 1..];
        let name = tag.split_whitespace().next().unwrap_or("");
        match name {
            "br" | "br/" => out.push('\n'),
            "b" | "kbd" | "strong" => open.push((Mark::Bold, out.len())),
            "small" => open.push((Mark::Small, out.len())),
            "/b" | "/kbd" | "/strong" | "/small" => {
                let want = if name == "/small" { Mark::Small } else { Mark::Bold };
                if let Some(pos) = open.iter().rposition(|(m, _)| *m == want) {
                    let (m, start) = open.remove(pos);
                    if start < out.len() {
                        marks.push((start..out.len(), m));
                    }
                }
            }
            _ => {}
        }
    }
    out.push_str(rest);
    marks.sort_by_key(|(r, _)| r.start);
    (out, marks)
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Bold,
    Small,
}

/// The changelog's light markdown as this markup: **bold** in bold, `code` as plain text,
/// and anything that looks like markup kept as written.
pub fn from_markdown(md: &str) -> String {
    let escaped = md.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('`', "");
    let mut out = String::with_capacity(escaped.len() + 16);
    let mut parts = escaped.split("**").peekable();
    let (mut bold, mut at) = (false, 0);
    while let Some(part) = parts.next() {
        out.push_str(part);
        at += part.len() + 2;
        if parts.peek().is_some() {
            // a ** with no partner further on stays as written
            let closes = bold || escaped.get(at..).is_some_and(|r| r.contains("**"));
            out.push_str(match (closes, bold) {
                (false, _) => "**",
                (true, false) => "<b>",
                (true, true) => "</b>",
            });
            bold ^= closes;
        }
    }
    out
}

/// Text with its <b> parts in `bold` (a colour, or None to keep the text's own) and weight.
pub fn rich(s: &str, bold: Option<Hsla>) -> StyledText {
    let (text, marks) = parse(s);
    let highlights: Vec<_> = marks
        .into_iter()
        .filter(|(r, _)| !r.is_empty())
        .map(|(r, m)| {
            let style = match m {
                Mark::Bold => HighlightStyle { font_weight: Some(FontWeight::BOLD), color: bold, ..Default::default() },
                Mark::Small => HighlightStyle { color: Some(crate::theme::c(crate::theme::DIM)), font_weight: Some(FontWeight::NORMAL), ..Default::default() },
            };
            (r, style)
        })
        .collect();
    // overlapping ranges aren't allowed: keep the first of any that overlap
    let mut kept: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for (r, h) in highlights {
        if kept.last().is_none_or(|(k, _)| k.end <= r.start) {
            kept.push((r, h));
        }
    }
    StyledText::new(SharedString::from(text)).with_highlights(kept)
}

/// "12c" or "1.4 div", as the game's traders say it.
pub fn money(chaos: f64, divine: Option<f64>) -> String {
    if let Some(d) = divine.filter(|d| *d > 0. && chaos >= *d) {
        let n = chaos / d;
        let n = if chaos >= d * 10. { format!("{n:.0}") } else { format!("{n:.1}") };
        return tf("prices.div", &[("n", &n)]);
    }
    let n = if chaos < 10. { format!("{}", (chaos * 10.).round() / 10.) } else { format!("{}", chaos.round()) };
    tf("prices.chaos", &[("n", &n)])
}

/// "just now", "5 min ago", "2 h ago".
pub fn ago(secs: u64) -> String {
    let m = poe_tracker_core::app::now_secs().saturating_sub(secs) / 60;
    if m < 1 {
        t("time.justNow")
    } else if m < 60 {
        tf("time.minAgo", &[("count", &m)])
    } else {
        tf("time.hoursAgo", &[("count", &(m / 60))])
    }
}

/// A play time: "m:ss", or "h:mm:ss" from an hour.
pub fn clock(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_changelogs_markdown_becomes_markup() {
        use super::{from_markdown, parse, Mark};
        let (text, marks) = parse(&from_markdown("Tick **Don't link** in `Build` & <go>"));
        assert_eq!(text, "Tick Don't link in Build & <go>");
        assert!(marks.len() == 1 && marks[0].0 == (5..15) && marks[0].1 == Mark::Bold);
        assert_eq!(parse(&from_markdown("a ** b")).0, "a ** b");
    }

    use super::*;

    #[test]
    fn markup_comes_out_and_bold_is_kept() {
        let (text, marks) = parse("Open <b>Build</b> &amp; go<br>on");
        assert_eq!(text, "Open Build & go\non");
        assert_eq!(marks.len(), 1);
        assert_eq!(&text[marks[0].0.clone()], "Build");
        assert_eq!(plain("<small class=\"hint\">x</small> y"), "x y");
    }

    #[test]
    fn clocks_read_like_the_game() {
        assert_eq!(clock(65), "1:05");
        assert_eq!(clock(3725), "1:02:05");
    }
}
