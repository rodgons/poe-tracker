// A Loadout as a text code to copy and paste: for a backup, or for a friend. It carries the
// Build as the player pasted it (a code or a link), the spec and set picks, the Character, its
// points and its Leveling guide progress.
use crate::store::GuideProgress;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

/// What starts every code, with its format's version.
const PREFIX: &str = "POET1-";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared {
    pub name: String,
    /// the Build as the player pasted it: a PoB code, or a pobb.in or pastebin link
    pub input: String,
    pub spec: usize,
    pub skill_set: Option<usize>,
    pub item_set: Option<usize>,
    pub character: String,
    pub account: String,
    pub allocated: Vec<u32>,
    pub league: String,
    pub guide: Option<GuideProgress>,
}

pub fn encode(s: &Shared) -> String {
    let json = serde_json::to_vec(s).unwrap_or_default();
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = z.write_all(&json);
    format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(z.finish().unwrap_or_default()))
}

/// Reads a code back; Err says why it isn't one (in the player's Language).
pub fn decode(code: &str) -> Result<Shared, String> {
    let bad = || crate::i18n::tr("msg.notALoadoutCode", &[]);
    // chat apps wrap long text: the code's own characters only
    let code: String = code.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let body = code.strip_prefix(PREFIX).ok_or_else(bad)?;
    let bytes = URL_SAFE_NO_PAD.decode(body.trim_end_matches('=')).map_err(|_| bad())?;
    let mut json = Vec::new();
    flate2::read::DeflateDecoder::new(&bytes[..]).take(8 << 20).read_to_end(&mut json).map_err(|_| bad())?;
    serde_json::from_slice(&json).map_err(|_| bad())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loadout_code_reads_back() {
        let s = Shared {
            name: "RF league start".into(),
            input: "https://pobb.in/abc123".into(),
            spec: 2,
            character: "Hero".into(),
            allocated: (0..120).map(|n| 10_000 + n * 37).collect(),
            guide: Some(GuideProgress { step: 42, level: Some(31), deaths: vec![0, 1, 0, 2], ..GuideProgress::default() }),
            ..Shared::default()
        };
        let code = encode(&s);
        assert!(code.starts_with("POET1-"));
        assert!(code.len() < 1200, "short enough to paste in a chat: {}", code.len());
        // wrapped by a chat app
        let wrapped: String = code.chars().enumerate().flat_map(|(i, c)| if i % 60 == 59 { vec![c, '\n'] } else { vec![c] }).collect();
        let back = decode(&format!("  {wrapped} ")).unwrap();
        assert_eq!((back.name.as_str(), back.spec, back.allocated.len()), ("RF league start", 2, 120));
        let g = back.guide.unwrap();
        assert_eq!((g.step, g.level, g.deaths), (42, Some(31), vec![0, 1, 0, 2]));
        assert!(decode("eNrtW...").is_err());
        assert!(decode("POET1-!!!").is_err());
    }
}
