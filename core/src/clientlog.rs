// The game's Client.txt: where it lives, and the lines that matter for the tree.
// Read-only; the app only ever reads new lines the game appends.
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Event {
    Allocated { id: String, name: String },
    Unallocated { id: String, name: String },
    /// a level-up line: tells which character is playing
    LevelUp { character: String, level: u32 },
    /// a character in the player's party or area died (the player's own, among others)
    Slain { character: String },
    /// the player changed area: its internal id ("1_1_2", "HideoutFelled") and level.
    /// Logged on every area load, in English on every client. `at`: the line's time.
    Entered { area: String, level: u32, at: Option<u64> },
    /// the game started (a new session in the same log): time before it was a break
    Opened,
}

/// A line's "2026/11/10 12:06:02" as seconds, for measuring time between lines. The
/// clock is the player's local one, so only differences mean anything.
pub fn time_of(line: &str) -> Option<u64> {
    let b = line.as_bytes();
    if b.len() < 19 || b[4] != b'/' || b[7] != b'/' || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| line.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    // days from 1970-01-01 for a Gregorian date (Howard Hinnant's days_from_civil)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    u64::try_from(days * 86400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Turns one log line into an event, if it's one the app uses.
pub fn parse(line: &str) -> Option<Event> {
    // "2026/11/13 16:00:00 ***** LOG FILE OPENING *****", never after a "] " (chat)
    if line.contains("***** LOG FILE OPENING *****") && !line.contains("] ") && time_of(line).is_some() {
        return Some(Event::Opened);
    }
    // "2026/11/10 12:06:02 3336199872 e63da844 [INFO Client 54611] message"
    let msg = &line[line.find("] ")? + 2..];
    let msg = msg.trim_end();
    for (prefix, allocated) in [
        ("Successfully allocated passive skill id: ", true),
        ("Successfully unallocated passive skill id: ", false),
    ] {
        if let Some(rest) = msg.strip_prefix(prefix) {
            let (id, name) = rest.split_once(", name: ")?;
            let (id, name) = (id.trim().to_string(), name.trim().to_string());
            return Some(if allocated { Event::Allocated { id, name } } else { Event::Unallocated { id, name } });
        }
    }
    // a mastery logs its chosen effect, then the mastery node's id:
    // "Successfully allocated mastery effect id: 38814, mastery: mastery_cold59, name: Cold Mastery"
    for (prefix, allocated) in [
        ("Successfully allocated mastery effect id: ", true),
        ("Successfully unallocated mastery effect id: ", false),
    ] {
        if let Some(rest) = msg.strip_prefix(prefix) {
            let (_effect, rest) = rest.split_once(", mastery: ")?;
            let (id, name) = rest.split_once(", name: ")?;
            let (id, name) = (id.trim().to_string(), name.trim().to_string());
            return Some(if allocated { Event::Allocated { id, name } } else { Event::Unallocated { id, name } });
        }
    }
    // "Generating level 2 area \"1_1_2\" with seed 2103837163" (the localised
    // "You have entered" can't tell The Coast in Act 1 from the one in Act 6)
    if let Some(rest) = msg.strip_prefix("Generating level ") {
        let (level, rest) = rest.split_once(" area \"")?;
        let (area, _) = rest.split_once('"')?;
        return Some(Event::Entered { area: area.to_string(), level: level.parse().ok()?, at: time_of(line) });
    }
    // ": YourChar (Inquisitor) is now level 80" and ": YourChar has been slain.", in the game
    // client's language
    let rest = msg.strip_prefix(": ")?;
    let (level_ups, deaths) = templates();
    if let Some(e) = level_ups.iter().find_map(|t| level_up(rest, t)) {
        return Some(e);
    }
    // every death line is the name, then its words: one comparison per language
    let (name, after) = rest.split_at(rest.find(' ')?);
    (!name.is_empty() && deaths.iter().any(|d| d == after)).then(|| Event::Slain { character: name.to_string() })
}

/// The level-up and death lines in every game client language (data/log-phrases.json), whatever
/// the app's own Language: the game's language is the player's choice in the game.
fn templates() -> &'static (Vec<String>, Vec<String>) {
    static ALL: std::sync::OnceLock<(Vec<String>, Vec<String>)> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let data: serde_json::Value = serde_json::from_str(include_str!("../data/log-phrases.json")).expect("bundled log phrases");
        let all = |key: &str| data[key].as_object().expect(key).values().filter_map(|v| v.as_str().map(String::from));
        // a death line's template is "{name}" and the words after it: kept as those words
        let deaths = all("slain").map(|t| t.strip_prefix("{name}").expect("a death line starts with the name").to_string()).collect();
        (all("levelUp").collect(), deaths)
    })
}

fn level_up(rest: &str, template: &str) -> Option<Event> {
    match fill(rest, template)? {
        (Some(character), Some(level)) => Some(Event::LevelUp { character, level }),
        _ => None,
    }
}

/// Matches `rest` against one template: literal text with {name}, {class} and {level} slots.
/// Gives the name and the level, each when the template has it.
fn fill(rest: &str, template: &str) -> Option<(Option<String>, Option<u32>)> {
    let (mut character, mut level) = (None, None);
    let mut text = rest;
    let mut tpl = template;
    while !tpl.is_empty() {
        // the text after the last slot must end the line
        let Some(open) = tpl.find('{') else {
            text = text.strip_prefix(tpl)?;
            break;
        };
        let literal = &tpl[..open];
        text = text.strip_prefix(literal)?;
        let close = open + tpl[open..].find('}')?;
        let slot = &tpl[open + 1..close];
        tpl = &tpl[close + 1..];
        // a slot runs to the next literal (or the line's end)
        let next = tpl.find('{').map_or(tpl, |i| &tpl[..i]);
        let end = if slot == "level" {
            text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len())
        } else if next.is_empty() {
            text.len()
        } else {
            text.find(next)?
        };
        let value = &text[..end];
        match slot {
            "name" if !value.is_empty() && !value.contains(' ') => character = Some(value.to_string()),
            "level" => level = Some(value.parse().ok()?),
            "class" => {}
            _ => return None,
        }
        text = &text[end..];
    }
    text.is_empty().then_some(())?;
    Some((character, level))
}

/// Where the game usually writes Client.txt, most likely first.
pub fn candidates() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let mut out = Vec::new();
    if let Some(home) = &home {
        if cfg!(target_os = "macos") {
            out.push(home.join("Library/Application Support/Path of Exile/Cache/Logs/Client.txt"));
            // Steam on macOS keeps the standalone client's Cache/Logs layout (seen on the owner's Mac)
            out.push(home.join("Library/Application Support/Steam/steamapps/common/Path of Exile/Cache/Logs/Client.txt"));
            out.push(home.join("Library/Application Support/Steam/steamapps/common/Path of Exile/logs/Client.txt"));
        }
        if cfg!(target_os = "linux") {
            out.push(home.join(".local/share/Steam/steamapps/common/Path of Exile/logs/Client.txt"));
            out.push(home.join(".steam/steam/steamapps/common/Path of Exile/logs/Client.txt"));
        }
    }
    if cfg!(target_os = "windows") {
        out.push(PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Path of Exile\logs\Client.txt"));
        out.push(PathBuf::from(r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile\logs\Client.txt"));
        out.push(PathBuf::from(r"C:\Program Files\Grinding Gear Games\Path of Exile\logs\Client.txt"));
        // Epic installs the game wherever the player chose; its manifests say where
        let data = std::env::var_os("ProgramData").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
        if let Ok(dir) = std::fs::read_dir(data.join(r"Epic\EpicGamesLauncher\Data\Manifests")) {
            for f in dir.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "item")) {
                if let Some(at) = std::fs::read_to_string(f.path()).ok().and_then(|t| epic_install(&t)) {
                    out.push(at.join("logs").join("Client.txt"));
                }
            }
        }
    }
    // a Steam library on another drive (D:\SteamLibrary…): Steam lists them all
    let steam_roots: Vec<PathBuf> = if cfg!(target_os = "windows") {
        vec![PathBuf::from(r"C:\Program Files (x86)\Steam")]
    } else if cfg!(target_os = "macos") {
        home.iter().map(|h| h.join("Library/Application Support/Steam")).collect()
    } else {
        home.iter().flat_map(|h| [h.join(".local/share/Steam"), h.join(".steam/steam")]).collect()
    };
    for root in steam_roots {
        let Ok(vdf) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) else { continue };
        for lib in steam_libraries(&vdf) {
            let game = lib.join("steamapps").join("common").join("Path of Exile");
            for log in [game.join("logs").join("Client.txt"), game.join("Cache").join("Logs").join("Client.txt")] {
                if !out.contains(&log) {
                    out.push(log);
                }
            }
        }
    }
    out
}

/// The library folders in Steam's `libraryfolders.vdf`: each `"path"` value, unescaped.
fn steam_libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("\"path\"")?.trim();
            let value = rest.strip_prefix('"')?.strip_suffix('"')?;
            Some(PathBuf::from(value.replace(r"\\", r"\")))
        })
        .collect()
}

/// Where an Epic Games manifest (`*.item`, JSON) says Path of Exile is installed; None for other games.
fn epic_install(manifest: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(manifest).ok()?;
    let name = v.get("DisplayName")?.as_str()?;
    if name.trim() != "Path of Exile" {
        return None;
    }
    Some(PathBuf::from(v.get("InstallLocation")?.as_str()?))
}

/// The Client.txt the game wrote to last. An old install's log (say, the
/// standalone client after moving to Steam) stays behind and mustn't win.
pub fn find() -> Option<PathBuf> {
    newest(candidates())
}

fn newest(paths: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    paths
        .into_iter()
        .filter_map(|p| Some((std::fs::metadata(&p).ok().filter(|m| m.is_file())?.modified().ok()?, p)))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, p)| p)
}

/// Follows a log file, handing each new line to `on_line`. Starts at the current
/// end (the Seed covers what came before) and starts over if the file shrinks.
/// Returns when `keep_going` says the watched file changed.
pub fn follow(path: &Path, mut on_line: impl FnMut(&str), mut keep_going: impl FnMut() -> bool) {
    let mut pos = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    // bytes, not text: a write can stop inside a multi-byte character (any non-English
    // client), which must wait for the rest of it rather than turn into �
    let mut partial: Vec<u8> = Vec::new();
    while keep_going() {
        std::thread::sleep(Duration::from_millis(500));
        let Ok(len) = std::fs::metadata(path).map(|m| m.len()) else { continue };
        if len < pos {
            pos = 0;
            partial.clear();
        }
        if len == pos {
            continue;
        }
        let Ok(mut file) = File::open(path) else { continue };
        if file.seek(SeekFrom::Start(pos)).is_err() {
            continue;
        }
        let mut reader = BufReader::new(file);
        let mut buf = Vec::new();
        while let Ok(n) = reader.read_until(b'\n', &mut buf) {
            if n == 0 {
                break;
            }
            pos += n as u64;
            partial.append(&mut buf);
            // a line the game is still writing waits for its newline
            if partial.ends_with(b"\n") {
                on_line(String::from_utf8_lossy(&partial).trim_end_matches(['\r', '\n']));
                partial.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locks::Locked;

    #[test]
    fn finds_steam_libraries_on_other_drives() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
			"238960"		"41234567"
		}
	}
}"#;
        assert_eq!(steam_libraries(vdf), [PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);
        assert_eq!(steam_libraries(r#""path"		"/home/x/Games/Steam""#), [PathBuf::from("/home/x/Games/Steam")]);
    }

    #[test]
    fn reads_the_epic_manifest_for_path_of_exile_only() {
        let poe = r#"{"DisplayName": "Path of Exile", "InstallLocation": "E:\\Games\\PathOfExile", "AppName": "x"}"#;
        assert_eq!(epic_install(poe), Some(PathBuf::from(r"E:\Games\PathOfExile")));
        assert_eq!(epic_install(r#"{"DisplayName": "Fortnite", "InstallLocation": "C:\\F"}"#), None);
        assert_eq!(epic_install("not json"), None);
    }

    const HEAD: &str = "2026/11/10 12:06:02 3336199872 e63da844 [INFO Client 54611] ";

    #[test]
    fn reads_allocations() {
        assert_eq!(
            parse(&format!("{HEAD}Successfully allocated passive skill id: life_regeneration1087, name: Life Regeneration")),
            Some(Event::Allocated { id: "life_regeneration1087".into(), name: "Life Regeneration".into() })
        );
        assert_eq!(
            parse(&format!("{HEAD}Successfully unallocated passive skill id: melee_damage42, name: Melee Damage\r")),
            Some(Event::Unallocated { id: "melee_damage42".into(), name: "Melee Damage".into() })
        );
    }

    #[test]
    fn reads_mastery_allocations() {
        let line = "2026/11/13 16:22:59 3610817413 22ee3486 [INFO Client 84121] Successfully allocated mastery effect id: 38814, mastery: mastery_cold59, name: Cold Mastery";
        let cold = Event::Allocated { id: "mastery_cold59".into(), name: "Cold Mastery".into() };
        assert_eq!(parse(line), Some(cold));
        assert_eq!(
            parse(&format!("{HEAD}Successfully unallocated mastery effect id: 38814, mastery: mastery_cold59, name: Cold Mastery\r")),
            Some(Event::Unallocated { id: "mastery_cold59".into(), name: "Cold Mastery".into() })
        );
        // the id names a node on the bundled tree
        assert!(crate::tree::tree().node_for_log("mastery_cold59", "Cold Mastery", []).is_some());
    }

    #[test]
    fn reads_deaths_on_every_client_language() {
        // real lines from each game client (poe-log-events' test fixtures)
        for (line, name) in [
            (": CratoIgniteKal has been slain.", "CratoIgniteKal"),
            (": Testitestis wurde getötet.", "Testitestis"),
            (": gsdfewa vient de mourir.", "gsdfewa"),
            (": gagasw foi morto.", "gagasw"),
            (": asdsagqwgyx ha muerto.", "asdsagqwgyx"),
            (": asdaok был повержен.", "asdaok"),
            (": lkaspdp ถูกสังหาร", "lkaspdp"),
            (": oooasda 님이 사망했습니다.", "oooasda"),
        ] {
            assert_eq!(parse(&format!("{HEAD}{line}")), Some(Event::Slain { character: name.into() }), "{line}");
        }
        // someone saying it in chat isn't a death
        assert_eq!(parse(&format!("{HEAD}#Talker: Hero has been slain.")), None);
        assert_eq!(parse(&format!("{HEAD}: Two words has been slain.")), None);
    }

    #[test]
    fn reads_level_ups() {
        assert_eq!(
            parse(&format!("{HEAD}: Some_Char (Inquisitor) is now level 80")),
            Some(Event::LevelUp { character: "Some_Char".into(), level: 80 })
        );
    }

    #[test]
    fn reads_level_ups_on_every_client_language() {
        // real lines from each game client (poe-log-events' test fixtures)
        for (line, name) in [
            (": gagasw (Templário) chegou no nível 2", "gagasw"),
            (": asdsagqwgyx (Templario) es ahora nivel 2", "asdsagqwgyx"),
            (": Testitestis (Adelstochter) hat Stufe 2 erreicht.", "Testitestis"),
            (": gsdfewa (Héritière) a atteint le niveau 2.", "gsdfewa"),
            (": asdaok (Жрец) достигает 2 уровня", "asdaok"),
            (": ตอนนี้ lkaspdp (Templar) เข้าสู่เลเวล 2 แล้ว", "lkaspdp"),
            (": oooasda(템플러) 님이 2레벨이 되었습니다.", "oooasda"),
            // a class name with a space, as some translations have
            (": Ana (Chefe Guerreiro) chegou no nível 31", "Ana"),
        ] {
            let level = if name == "Ana" { 31 } else { 2 };
            assert_eq!(parse(&format!("{HEAD}{line}\r")), Some(Event::LevelUp { character: name.into(), level }), "{line}");
        }
    }

    #[test]
    fn ignores_chat_that_looks_like_a_level_up() {
        assert_eq!(parse(&format!("{HEAD}: Some Char (Witch) is now level 3")), None);
        assert_eq!(parse(&format!("{HEAD}: Some_Char (Witch) is now level 3 lol")), None);
        assert_eq!(parse(&format!("{HEAD}: Some_Char (Witch) is now level x")), None);
    }

    #[test]
    fn reads_line_times() {
        assert_eq!(time_of("1970/01/01 00:00:10 x"), Some(10));
        let a = time_of("2026/02/28 23:59:30 1 a [INFO Client 1] x").unwrap();
        let b = time_of("2026/03/01 00:00:15 1 a [INFO Client 1] x").unwrap();
        assert_eq!(b - a, 45, "across a month end");
        assert_eq!(time_of("not a time at all, nope"), None);
        assert_eq!(parse("2026/11/13 16:00:00 ***** LOG FILE OPENING *****\r"), Some(Event::Opened));
        assert_eq!(parse(&format!("{HEAD}: Someone: ***** LOG FILE OPENING *****")), None);
    }

    #[test]
    fn reads_area_changes() {
        let debug = "2026/11/10 12:06:02 10811171 1186a8e1 [DEBUG Client 23728] ";
        assert_eq!(
            parse(&format!("{debug}Generating level 2 area \"1_1_2\" with seed 2103837163")),
            Some(Event::Entered { area: "1_1_2".into(), level: 2, at: time_of(HEAD) })
        );
        assert_eq!(
            parse(&format!("{debug}Generating level 60 area \"HideoutBattleground\" with seed 1\r")),
            Some(Event::Entered { area: "HideoutBattleground".into(), level: 60, at: time_of(HEAD) })
        );
        // the localised chat line no longer counts
        assert_eq!(parse(&format!("{HEAD}: You have entered The Coast.")), None);
    }

    #[test]
    fn ignores_other_lines() {
        assert_eq!(parse(&format!("{HEAD}#Someone: You have entered The Coast.")), None);
        assert_eq!(parse(&format!("{HEAD}@From Trader: is now level 5")), None);
        assert_eq!(parse("***** LOG FILE OPENING *****"), None);
    }

    #[test]
    fn picks_the_log_written_last() {
        let dir = std::env::temp_dir().join(format!("poe-tracker-find-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (old, new) = (dir.join("old.txt"), dir.join("new.txt"));
        std::fs::write(&new, "x").unwrap();
        std::fs::write(&old, "x").unwrap();
        let file = std::fs::File::options().write(true).open(&old).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(86400 * 11)).unwrap();
        // the stale log comes first, as the standalone path does
        assert_eq!(newest([old.clone(), dir.join("missing.txt"), new.clone()]), Some(new));
        assert_eq!(newest([dir.join("missing.txt")]), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn follows_appended_lines() {
        let dir = std::env::temp_dir().join(format!("poe-tracker-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Client.txt");
        std::fs::write(&path, "old line\n").unwrap();
        let writer = {
            let path = path.clone();
            std::thread::spawn(move || {
                use std::io::Write;
                std::thread::sleep(Duration::from_millis(200));
                let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                // stops inside the two bytes of "é"
                f.write_all(b"first\nsec\xC3").unwrap();
                f.flush().unwrap();
                std::thread::sleep(Duration::from_millis(700));
                f.write_all(b"\xA9ond\n").unwrap();
            })
        };
        let lines = std::sync::Mutex::new(Vec::new());
        let start = std::time::Instant::now();
        follow(&path, |l| lines.locked().push(l.to_string()), || start.elapsed() < Duration::from_millis(2200));
        writer.join().unwrap();
        assert_eq!(*lines.locked(), vec!["first", "secéond"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
