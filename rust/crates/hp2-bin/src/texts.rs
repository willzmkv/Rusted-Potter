//! The game's words in another language: the Portuguese its disc has beside the English, with ours where that is
//! missing (`assets/ptbr.toml`), or the player's own from `textos.toml`, next to the settings file. `tools/texts/edit.py`
//! writes that one; it is read again when it changes.

use hp2_config::GameText;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

#[derive(Default)]
struct Texts {
    which: Option<GameText>,
    file: Option<SystemTime>,
    looked: Option<Instant>,
    by_id: HashMap<u32, String>,
    /// Where in the guest's memory a text has been put. The game keeps such addresses, so they stay.
    placed: HashMap<String, u32>,
}

/// The disc's Portuguese leaves a good part of its pages and prompts in English: those are ours.
const OURS: &str = include_str!("../assets/ptbr.toml");

static TEXTS: Mutex<Option<Texts>> = Mutex::new(None);

/// The game copies a subtitle to a place for 2048 letters without looking how long it is.
const LONGEST: usize = 2000;

/// Takes in the setting, and the player's file if it has changed; looks at most once a second. Has to have run before
/// the game starts, which keeps what it is given.
pub fn keep_up(which: GameText, config: &Path) {
    let own = &config.with_file_name("textos.toml");
    let Ok(mut texts) = TEXTS.lock() else { return };
    let t = texts.get_or_insert_with(Texts::default);
    let changed = t.which != Some(which);
    if !changed && (which != GameText::Own || t.looked.is_some_and(|at| at.elapsed() < Duration::from_secs(1))) {
        return;
    }
    t.looked = Some(Instant::now());
    let file = std::fs::metadata(own).and_then(|m| m.modified()).ok();
    if !changed && file == t.file {
        return;
    }
    (t.which, t.file) = (Some(which), file);
    let players = match which {
        GameText::Own => std::fs::read_to_string(own).map_err(|e| e.to_string()).and_then(|s| players(&s)),
        _ => Ok(HashMap::new()),
    };
    if let Err(e) = &players {
        log::warn!("[TEXT] {}: {e}", own.display());
    }
    if players.is_err() && !changed {
        return; // a file with a mistake in it leaves the texts as they were
    }
    t.by_id = match which {
        GameText::Disc => HashMap::new(),
        GameText::PtBr | GameText::Own => portuguese(&crate::find_game_dir()),
    };
    if !t.by_id.is_empty() {
        t.by_id.extend(self::players(OURS).unwrap_or_default());
    }
    t.by_id.extend(players.unwrap_or_default());
    log::info!("[TEXT] {which:?}: {} texts", t.by_id.len());
}

fn portuguese(game: &Path) -> HashMap<u32, String> {
    let files = std::fs::read_dir(game.join("_BRA")).into_iter().flatten().flatten().map(|f| f.path());
    files.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bin"))).filter_map(|p| std::fs::read(p).ok()).flat_map(|d| spoken(table(&d))).collect()
}

/// Some of the Portuguese is blank where the English is not: those stay as the disc has them.
fn spoken(texts: Vec<(u32, String)>) -> impl Iterator<Item = (u32, String)> {
    texts.into_iter().filter(|(_, t)| !t.trim().is_empty())
}

/// A `text*.bin`: version 1, how many, then for each its number and where its UTF-16 text begins.
fn table(d: &[u8]) -> Vec<(u32, String)> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let count = if u16_at(0) == Some(1) { u16_at(2).unwrap_or(0) } else { 0 };
    (0..count as usize)
        .filter_map(|i| {
            let (id, at) = (u32_at(4 + 8 * i)?, u32_at(8 + 8 * i)? as usize);
            let units: Vec<u16> = (0..).map_while(|n| u16_at(at + 2 * n)).take_while(|c| *c != 0).collect();
            Some((id, String::from_utf16_lossy(&units)))
        })
        .collect()
}

fn players(file: &str) -> Result<HashMap<u32, String>, String> {
    #[derive(serde::Deserialize)]
    struct File {
        #[serde(default)]
        texts: HashMap<String, String>,
    }
    let file: File = toml::from_str(file).map_err(|e| e.to_string())?;
    Ok(file.texts.into_iter().filter_map(|(id, text)| Some((id.parse().ok()?, text))).filter(|(_, t)| !t.trim().is_empty()).collect())
}

/// The game asks for a text by its number: where in its memory it is, or 0 to have the disc's.
#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_text(id: u32) -> u32 {
    extern "C" {
        fn xbox_HeapAlloc(size: u32, alignment: u32) -> u32;
    }
    hp2_ffi::ffi_guard(0, || {
        let Ok(mut texts) = TEXTS.lock() else { return 0 };
        let Some(t) = texts.as_mut() else { return 0 };
        let Some(text) = t.by_id.get(&id) else { return 0 };
        if let Some(at) = t.placed.get(text) {
            return *at;
        }
        let units: Vec<u16> = text.encode_utf16().take(LONGEST).chain([0]).collect();
        // SAFETY: the guest's own allocator, called on its thread, gives an address with room for all of the text.
        let at = unsafe {
            let at = xbox_HeapAlloc(units.len() as u32 * 2, 16);
            if at != 0 {
                let to = (hp2_ffi::g_xbox_mem_offset as usize + at as usize) as *mut u16;
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
            }
            at
        };
        if at != 0 {
            t.placed.insert(text.clone(), at);
        }
        at
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_own_portuguese_is_read_whole() {
        let ours = players(OURS).unwrap();
        assert_eq!(ours.len(), OURS.lines().filter(|l| l.contains(" = ")).count());
        assert_eq!(ours[&4188], "\u{1701} Sim");
        assert!(ours.values().all(|t| t.encode_utf16().count() < LONGEST));
    }

    #[test]
    fn a_table_of_the_games_is_read() {
        let mut d = vec![1, 0, 2, 0, 7, 0, 0, 0, 20, 0, 0, 0, 9, 0, 0, 0, 26, 0, 0, 0];
        for c in "Oi\0Não\0".encode_utf16() {
            d.extend(c.to_le_bytes());
        }
        assert_eq!(table(&d), [(7, "Oi".into()), (9, "Não".into())]);
        assert_eq!(spoken(vec![(7, "".into()), (9, "Não".into())]).collect::<Vec<_>>(), [(9, "Não".into())]);
        assert!(table(&d[..19]).len() < 2 && table(&[]).is_empty());
    }

    #[test]
    fn the_players_file_leaves_out_what_is_blank() {
        let t = players("[texts]\n25 = \"Vai lá, Harry!\\nJá!\"\n26 = \" \"\n[speakers]\n25 = \"Jorge\"\n").unwrap();
        assert_eq!(t, HashMap::from([(25, "Vai lá, Harry!\nJá!".into())]));
        assert!(players("[texts\n").is_err());
    }
}
