//! `profile_buttons`: items in the Action menu of a profile that add that person to, or take them out of, the match
//! boost and attribute freeze name lists, or that person's club (not a human's) to the clubs to weaken. The choice is
//! written to tweaks.cfg (`first second [id]`, or the club's name), which the features read again while the game runs.
//!
//! The menu is added at 0x874658, where every path of the profile build (0x870700) meets right after the game's own
//! Action menu (ebp = menu, 0xffff when there is none). The click goes through the profile's handler (0x888260).

use super::*;

const BUILD: usize = 0x874658; // mov ebx,[esp+0x20]; mov eax,[ebx+0x61]
const BUILD_BYTES: [u8; 7] = [0x8b, 0x5c, 0x24, 0x20, 0x8b, 0x43, 0x61];
const VOTE_JUMP: usize = 0x8710b8; // the award vote path's jmp to BUILD: it has its own button in the same place
const CLICK: usize = 0x888260;
const CLICK_BYTES: [u8; 7] = [0x6a, 0xff, 0x68, 0x9b, 0x2f, 0x96, 0x00];
const BOOST: u16 = 0x51; // menu item ids (0x50 is "Make permanent")
const FREEZE: u16 = 0x52;
const WEAKEN: u16 = 0x53;
const SCREEN: u16 = 0x54;
const STAFF_COUNT: usize = 0xae2364;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut ON: bool = false;
static mut PREVIOUS_CLICK: usize = 0;

unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    ON = pairs.iter().any(|(k, v)| k == "profile_buttons" && v == "on");
}

/// The person's name, lower case, fit for a list entry.
pub(crate) unsafe fn name(person: usize) -> String {
    let part = |at: usize| -> String {
        let p = d(person + at);
        if p < 0x10000 || p >= 0xffff_0000 {
            return String::new();
        }
        core::slice::from_raw_parts(p as *const u8, 50)
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as char)
            .filter(|&c| !matches!(c, ',' | '#' | '[' | ']' | '@' | ':'))
            .collect::<String>()
            .trim()
            .to_lowercase()
    };
    let (first, second, common) = (part(4), part(8), part(0xc));
    if !second.is_empty() {
        format!("{first} {second}").trim().to_string()
    } else if !common.is_empty() {
        common
    } else {
        first
    }
}

fn config() -> std::path::PathBuf {
    std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into())
}

/// The value and the comment of a `key = value  # comment` line, if it is that key's.
fn parts<'a>(line: &'a str, key: &str) -> Option<(&'a str, &'a str)> {
    let (k, rest) = line.split_once('=')?;
    if k.trim() != key {
        return None;
    }
    let (value, comment) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    Some((value.trim(), comment))
}

/// The value of a key in tweaks.cfg (the last line that has it).
pub(crate) fn value(key: &str) -> Option<String> {
    let bytes = std::fs::read(config()).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    text.lines().rev().find_map(|l| parts(l, key)).map(|(v, _)| v.to_string())
}

/// Is there an entry in the list that `same` recognises?
fn listed(key: &str, same: &dyn Fn(&str) -> bool) -> bool {
    let Ok(bytes) = std::fs::read(config()) else { return false };
    let text = String::from_utf8_lossy(&bytes);
    text.lines().rev().find_map(|l| parts(l, key)).is_some_and(|(v, _)| v.split(',').any(|e| same(&e.trim().to_lowercase())))
}

/// Adds `entry` to the list, or takes every entry `same` recognises out of it. Other lines keep their exact bytes.
fn toggle(key: &str, entry: &str, same: &dyn Fn(&str) -> bool) -> std::io::Result<bool> {
    let path = config();
    let bytes = std::fs::read(&path)?;
    let add = !listed(key, same);
    let mut lines: Vec<Vec<u8>> = bytes.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
    let crlf = bytes.windows(2).any(|w| w == b"\r\n");
    // the last line of the key is the one that counts
    let found = lines.iter().rposition(|l| parts(&String::from_utf8_lossy(l), key).is_some());
    let (value, comment) = match found {
        Some(i) => {
            let line = String::from_utf8_lossy(lines[i].strip_suffix(b"\r").unwrap_or(&lines[i])).into_owned();
            let (v, c) = parts(&line, key).unwrap_or(("", ""));
            (v.to_string(), c.to_string())
        }
        None => (String::new(), String::new()),
    };
    let mut entries: Vec<String> = value.split(',').map(|e| e.trim().to_string()).filter(|e| !e.is_empty() && !same(&e.to_lowercase())).collect();
    if add {
        entries.push(entry.to_string());
    }
    let mut line = format!("{key} = {}", entries.join(", "));
    if !comment.is_empty() {
        line.push_str("  ");
        line.push_str(&comment);
    }
    if crlf {
        line.push('\r');
    }
    match found {
        Some(i) => lines[i] = line.into_bytes(),
        None => {
            if lines.last().is_some_and(|l| l.is_empty()) {
                lines.pop();
            }
            lines.push(line.into_bytes());
            lines.push(Vec::new());
        }
    }
    let temporary = path.with_extension("cfg.tmp");
    std::fs::write(&temporary, lines.join(&b'\n'))?;
    std::fs::rename(&temporary, &path)?;
    Ok(add)
}

/// Writes `key = value`, keeping the line's comment and every other line as it is.
pub(crate) fn set(key: &str, value: &str) -> std::io::Result<()> {
    let path = config();
    let bytes = std::fs::read(&path)?;
    let mut lines: Vec<Vec<u8>> = bytes.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
    let crlf = bytes.windows(2).any(|w| w == b"\r\n");
    let found = lines.iter().rposition(|l| parts(&String::from_utf8_lossy(l), key).is_some());
    let comment = found.map_or(String::new(), |i| {
        let line = String::from_utf8_lossy(lines[i].strip_suffix(b"\r").unwrap_or(&lines[i])).into_owned();
        parts(&line, key).map_or(String::new(), |(_, c)| c.to_string())
    });
    let mut line = format!("{key} = {value}");
    if !comment.is_empty() {
        line.push_str("  ");
        line.push_str(&comment);
    }
    if crlf {
        line.push('\r');
    }
    match found {
        Some(i) => lines[i] = line.into_bytes(),
        None => {
            if lines.last().is_some_and(|l| l.is_empty()) {
                lines.pop();
            }
            lines.push(line.into_bytes());
            lines.push(Vec::new());
        }
    }
    let temporary = path.with_extension("cfg.tmp");
    std::fs::write(&temporary, lines.join(&b'\n'))?;
    std::fs::rename(&temporary, &path)
}

/// The person's club, if it is one that can be weakened: not a human manager's.
pub(crate) unsafe fn other_club(person: usize) -> usize {
    let club = d(person + 0x39);
    if club < 0x10000 {
        return 0;
    }
    let manager = d(club + 0xcf);
    if manager >= 0x10000 && d(manager) + 16 >= d(STAFF_COUNT) {
        0
    } else {
        club
    }
}

/// Does a list entry mean this person?
fn by_id(id: usize) -> impl Fn(&str) -> bool {
    let tag = format!("[{id}]");
    move |e| e.ends_with(&tag)
}

/// Does a list entry mean this club?
unsafe fn by_club(club: usize) -> impl Fn(&str) -> bool {
    let (long, short) = (escolha::club_name(club), escolha::club_short_name(club));
    move |e| e == long || e == short
}

/// Portuguese is one of the game's languages 9 and 17.
unsafe fn portuguese() -> bool {
    matches!(d(0x9eb2dc), 9 | 17)
}

/// Called with the `pushad` block; the profile build's frame is right above it: the person at +0x20, the kit colours
/// at +0x14 and +0x18.
unsafe extern "C" fn menu(regs: usize) {
    read();
    let screen = tela_reforco::on();
    if !ON && !screen {
        return;
    }
    let frame = regs + 32;
    let person = d(frame + 0x20);
    if person < 0x10000 {
        return;
    }
    let id = d(person);
    // boost needs a player sheet; freeze works on the database's staff (grey players are not developed daily)
    let boost = ON && d(person + 0x61) != 0;
    let freeze = ON && id < d(STAFF_COUNT);
    let club = if ON { other_club(person) } else { 0 };
    if !boost && !freeze && club == 0 && !screen {
        return;
    }
    let mut area = d(regs + 8) & 0xffff; // the saved ebp
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize);
    let sprintf: unsafe extern "C" fn(*mut u8, *const u8) -> usize = core::mem::transmute(0x66f4e0usize);
    if area == 0xffff {
        let button: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize) -> usize =
            core::mem::transmute(0x804030usize);
        let new_area: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
            core::mem::transmute(0x55fba0usize);
        let mut label = [0u8; 64];
        sprintf(label.as_mut_ptr(), 0xa8560c as *const u8); // "Action", translated by the game
        let b = button(0xb74450, 0x294, 4, 0x311, 0x18, 0x30, d(frame + 0x18), 0xc, 1, d(frame + 0x14), label.as_ptr(), 0, 0);
        area = new_area(display, 0, 0, 0, 0, 0, 0, 0, 0, 0x130, w(0xae31aa) as u16 as usize, b & 0xffff) & 0xffff;
        if area == 0xffff {
            return;
        }
        *((regs + 8) as *mut usize) = area;
    }
    #[allow(clippy::type_complexity)]
    let item: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55f990usize);
    let add = |text: &str, code: u16| {
        let text = format!("{text}\0");
        sprintf(0xde1f64 as *mut u8, text.as_ptr());
        item(display, 2, 0, 0, 0, 0, 0, 0, 0x10, w(0xae31aa) as u16 as usize, w(0xaebdec) as u16 as usize, 1, 1, w(0xaebdea) as u16 as usize,
            0xde1f64, 0, code as usize, 0, area);
    };
    let pt = portuguese();
    if screen {
        add(if pt { "Tela dos ajustes" } else { "Rust Tweaks screen" }, SCREEN);
    }
    if boost {
        add(match (listed("match_boost_players", &by_id(id)), pt) {
            (false, false) => "Add match boost",
            (true, false) => "Remove match boost",
            (false, true) => "Reforco na partida",
            (true, true) => "Tirar o reforco",
        }, BOOST);
    }
    if freeze {
        add(match (listed("attribute_freeze_players", &by_id(id)), pt) {
            (false, false) => "Freeze attributes",
            (true, false) => "Unfreeze attributes",
            (false, true) => "Congelar atributos",
            (true, true) => "Descongelar atributos",
        }, FREEZE);
    }
    if club != 0 {
        add(match (listed("weaken_clubs", &by_club(club)), pt) {
            (false, false) => "Weaken his club",
            (true, false) => "Stop weakening his club",
            (false, true) => "Enfraquecer o clube",
            (true, true) => "Parar de enfraquecer",
        }, WEAKEN);
    }
}

#[unsafe(naked)]
unsafe extern "C" fn build_stub() {
    // pushad; menu(the block); popad; the two instructions replaced; back to 0x87465f
    core::arch::naked_asm!("pushad", "push esp", "call {m}", "add esp, 4", "popad", "mov ebx, dword ptr [esp+0x20]",
        "mov eax, dword ptr [ebx+0x61]", "push 0x87465f", "ret", m = sym menu);
}

/// The vote path: the two instructions, without the items.
#[unsafe(naked)]
unsafe extern "C" fn vote_stub() {
    core::arch::naked_asm!("mov ebx, dword ptr [esp+0x20]", "mov eax, dword ptr [ebx+0x61]", "push 0x87465f", "ret");
}

/// The profile's click handler (cdecl, the item's index). The item's id is read as the original does.
unsafe extern "C" fn click(index: i32) -> i32 {
    let index16 = index as i16;
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize);
    let mut id = if index16 == -1 { 0 } else { w(display + 0xba966 + index16 as usize * 0x18c) as u16 };
    if index16 == -1 || id == 0 {
        id = w(0xdd6bde) as u16;
    }
    if id == SCREEN {
        let parameter: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x7ff010usize);
        tela_reforco::open(parameter(0xb74450, 0));
        return -4;
    }
    if id == BOOST || id == FREEZE || id == WEAKEN {
        let parameter: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x7ff010usize);
        let person = parameter(0xb74450, 0);
        if person >= 0x10000 {
            let (key, entry, result) = if id == WEAKEN {
                let club = other_club(person);
                let entry = escolha::club_name(club);
                if entry.is_empty() {
                    return -4;
                }
                let result = toggle("weaken_clubs", &entry, &by_club(club));
                ("weaken_clubs", entry, result)
            } else {
                let key = if id == BOOST { "match_boost_players" } else { "attribute_freeze_players" };
                let entry = format!("{} [{}]", name(person), d(person)).trim().to_string();
                let result = toggle(key, &entry, &by_id(d(person)));
                (key, entry, result)
            };
            match result {
                Ok(added) => registro::linha(&format!("profile button: {entry} {} {key}", if added { "added to" } else { "removed from" })),
                Err(e) => registro::linha(&format!("profile button: could not write tweaks.cfg ({e})")),
            }
        }
        return -4;
    }
    let previous: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(PREVIOUS_CLICK);
    previous(index)
}

/// After `efetivar::instalar`, which may already have taken the click handler: then it is chained.
pub(crate) unsafe fn instalar() {
    let off = |why: &str| registro::linha(&format!("profile_buttons: {why} differs from 3.9.68; off"));
    if core::slice::from_raw_parts(BUILD as *const u8, 7) != BUILD_BYTES {
        return off("the profile build at 0x874658");
    }
    let vote = *(VOTE_JUMP as *const u8) == 0xe9
        && (VOTE_JUMP + 5).wrapping_add(core::ptr::read_unaligned((VOTE_JUMP + 1) as *const i32) as usize) == BUILD;
    if !vote {
        return off("the profile build at 0x8710b8");
    }
    if *(CLICK as *const u8) == 0xe9 {
        PREVIOUS_CLICK = (CLICK + 5).wrapping_add(core::ptr::read_unaligned((CLICK + 1) as *const i32) as usize);
        crate::desviar(CLICK, click as *const () as usize);
    } else {
        match origem::trampolim(CLICK, &CLICK_BYTES, click as *const () as usize) {
            Some(t) => PREVIOUS_CLICK = t,
            None => return off("the profile click handler at 0x888260"),
        }
    }
    chamada::trocar(VOTE_JUMP, vote_stub as *const () as usize);
    crate::desviar(BUILD, build_stub as *const () as usize);
    read();
}
