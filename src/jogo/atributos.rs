//! `attribute_freeze`, `attribute_freeze_players`, `attribute_freeze_clubs`, `keep_attributes_over_20` and
//! `physio_heal_cap`.
//!
//! Freeze: after agevak's NoAttributeChanges patch, but for chosen people and without stopping the rest of their day.
//! Instead of skipping the development and training routines, they run as usual and the chosen people's attributes,
//! ability and personality are put back afterwards.
//!
//! Over 20: development and training clamp some attributes to 1..20, which pulls an edited 75 back to 20 at the first
//! change. With the key on, a value that was above 20 and was cut to 20 or less is put back, for everyone.
//!
//! Physio: an injury's variable days are multiplied by (35 - the club's best physio rating) / 20, which turns
//! negative above 35 and can heal at once. The cap limits the rating used there, not what the profile shows.

use super::*;

const DAILY_CALL: usize = 0x5cd9f1; // the only call of game_daily_staff_update
const DAILY: usize = 0x5ce2d0;
const TRAINING_CALL: usize = 0x8b21af; // the only call of TRAINING_MANAGER::apply_training_progress
const TRAINING: usize = 0x8b2be0;
const PHYSIO_CALLS: [usize; 2] = [0x62d5dc, 0x62d5fa]; // Injury::add_injury rating the club's physios
const RATING: usize = 0x544410;
const STAFF_TABLE: usize = 0xae23bc;
const STAFF_COUNT: usize = 0xae2364;
const STAFF_SIZE: usize = 0x6e;

static mut HUMAN: bool = false;
static mut ALL: bool = false;
static mut PLAYERS: Vec<String> = Vec::new();
static mut CLUBS: Vec<String> = Vec::new();
static mut OVER_20: bool = false;
static mut PHYSIO_CAP: i8 = 0;

/// The zero-terminated Latin-1 string at `at`, lower case.
unsafe fn text(at: usize, max: usize) -> String {
    if at < 0x10000 || at >= 0xffff_0000 {
        return String::new();
    }
    core::slice::from_raw_parts(at as *const u8, max).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>().trim().to_lowercase()
}

/// Is this person (player or staff) one of those to freeze?
unsafe fn frozen(person: usize) -> bool {
    if ALL {
        return true;
    }
    let club = d(person + 0x39); // the person's club job
    if club >= 0x10000 {
        // the managers are the last 16 staff: a club managed by one of them is a human's
        let manager = d(club + 0xcf);
        if HUMAN && manager >= 0x10000 && d(manager) + 16 >= d(STAFF_COUNT) {
            return true;
        }
        let clubs = &*core::ptr::addr_of!(CLUBS);
        if !clubs.is_empty() {
            let (long, short) = (text(club + 4, 51), text(club + 0x38, 26));
            if clubs.iter().any(|c| *c == long || *c == short) {
                return true;
            }
        }
    }
    let players = &*core::ptr::addr_of!(PLAYERS);
    if players.is_empty() {
        return false;
    }
    let (first, second, common) = (text(d(person + 4), 50), text(d(person + 8), 50), text(d(person + 0xc), 50));
    let full = format!("{first} {second}");
    players.iter().any(|p| *p == full || (!second.is_empty() && *p == second) || (!common.is_empty() && *p == common))
}

/// What a person had before the game's routine ran.
struct Before {
    person: usize,
    frozen: bool,
    who: [u8; 0x14],      // id, names, birth: the same person afterwards
    mind: [u8; 8],        // personality, +0x56..+0x5d of the staff record
    sheet: usize,         // the player sheet, 0 if none
    player: [u8; 0x45],   // its first 0x45 bytes
    staff: usize,         // the non-player sheet, 0 if none
    non_player: [u8; 0x23],
}

unsafe fn copy<const N: usize>(at: usize) -> [u8; N] {
    core::ptr::read_unaligned(at as *const [u8; N])
}

unsafe fn put(at: usize, from: &[u8]) {
    core::ptr::copy_nonoverlapping(from.as_ptr(), at as *mut u8, from.len());
}

unsafe fn remember(person: usize) -> Option<Before> {
    let is_frozen = (HUMAN || ALL || !(&*core::ptr::addr_of!(PLAYERS)).is_empty() || !(&*core::ptr::addr_of!(CLUBS)).is_empty()) && frozen(person);
    let sheet = d(person + 0x61);
    let staff = d(person + 0x69);
    if !is_frozen && !(OVER_20 && sheet >= 0x10000) {
        return None;
    }
    Some(Before {
        person,
        frozen: is_frozen,
        who: copy(person),
        mind: copy(person + 0x56),
        sheet: if sheet >= 0x10000 { sheet } else { 0 },
        player: if sheet >= 0x10000 { copy(sheet) } else { [0; 0x45] },
        staff: if staff >= 0x10000 { staff } else { 0 },
        non_player: if staff >= 0x10000 { copy(staff) } else { [0; 0x23] },
    })
}

unsafe fn restore(before: &Before) {
    let person = before.person;
    if copy::<0x14>(person) != before.who {
        return; // the record now holds somebody else
    }
    if before.sheet != 0 && d(person + 0x61) == before.sheet {
        if before.frozen {
            put(before.sheet + 0x5, &before.player[0x5..0x7]); // current ability
            put(before.sheet + 0x1b, &before.player[0x1b..0x45]); // attributes; positions stay free
        } else {
            for i in 0x1b..0x45 {
                let (old, new) = (before.player[i] as i8, *((before.sheet + i) as *const i8));
                if old > 20 && new < old && new <= 20 {
                    put(before.sheet + i, &[old as u8]);
                }
            }
        }
    }
    if before.frozen {
        put(person + 0x56, &before.mind);
        if before.staff != 0 && d(person + 0x69) == before.staff {
            put(before.staff + 0x4, &before.non_player[0x4..0x6]);
            put(before.staff + 0xe, &before.non_player[0xe..0x23]);
        }
    }
}

unsafe extern "C" fn daily() {
    let (table, count) = (d(STAFF_TABLE), d(STAFF_COUNT));
    let kept: Vec<Before> = (0..count).filter_map(|i| remember(table + i * STAFF_SIZE)).collect();
    let original: unsafe extern "C" fn() = core::mem::transmute(DAILY);
    original();
    for before in &kept {
        restore(before);
    }
}

unsafe extern "thiscall" fn training(this: usize, person: usize, deltas: usize) {
    let before = remember(person);
    let original: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(TRAINING);
    original(this, person, deltas);
    if let Some(before) = before {
        restore(&before);
    }
}

unsafe extern "C" fn physio_rating(non_player: usize, value: i8) -> i8 {
    let original: unsafe extern "C" fn(usize, i8) -> i8 = core::mem::transmute(RATING);
    original(non_player, value).min(PHYSIO_CAP)
}

fn names(v: &str) -> Vec<String> {
    v.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect()
}

pub(crate) unsafe fn instalar() {
    let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
    let Ok(bytes) = std::fs::read(path) else { return };
    let text = String::from_utf8_lossy(&bytes);
    for (k, v) in text.lines().filter_map(|l| l.split('#').next()?.split_once('=')) {
        match k.trim() {
            "attribute_freeze" => {
                HUMAN = v.trim() == "human";
                ALL = v.trim() == "all";
            }
            "attribute_freeze_players" => PLAYERS = names(v),
            "attribute_freeze_clubs" => CLUBS = names(v),
            "keep_attributes_over_20" => OVER_20 = v.trim() == "on",
            "physio_heal_cap" => PHYSIO_CAP = v.trim().parse::<u32>().map_or(0, |n| n.min(35) as i8),
            _ => {}
        }
    }
    let (players, clubs) = (&*core::ptr::addr_of!(PLAYERS), &*core::ptr::addr_of!(CLUBS));
    if HUMAN || ALL || OVER_20 || !players.is_empty() || !clubs.is_empty() {
        if chamada::vai_para(DAILY_CALL, DAILY) && chamada::vai_para(TRAINING_CALL, TRAINING) {
            chamada::trocar(DAILY_CALL, daily as *const () as usize);
            chamada::trocar(TRAINING_CALL, training as *const () as usize);
            registro::linha(&format!(
                "attribute freeze: all {}, human {}, {} name(s), {} club(s); keep over 20 {}",
                if ALL { "yes" } else { "no" },
                if HUMAN { "yes" } else { "no" },
                players.len(),
                clubs.len(),
                if OVER_20 { "on" } else { "off" }
            ));
        } else {
            registro::linha("attribute freeze: the development or training calls differ from 3.9.68; off");
        }
    }
    if PHYSIO_CAP > 0 {
        if PHYSIO_CALLS.iter().all(|&at| chamada::vai_para(at, RATING)) {
            for at in PHYSIO_CALLS {
                chamada::trocar(at, physio_rating as *const () as usize);
            }
            registro::linha(&format!("physio heal cap: {}", { PHYSIO_CAP }));
        } else {
            registro::linha("physio heal cap: the injury calls differ from 3.9.68; off");
        }
    }
}
