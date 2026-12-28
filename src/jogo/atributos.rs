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

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut GROUP: escolha::Group = escolha::Group::new();
static mut OVER_20: bool = false;
static mut PHYSIO_CAP: i8 = 0;

/// Is this person (player or staff) one of those to freeze?
unsafe fn frozen(person: usize) -> bool {
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    group.any() && group.has(person, d(person + 0x39), "attribute freeze") // +0x39: the person's club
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
    let is_frozen = frozen(person);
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
    read();
    let (table, count) = (d(STAFF_TABLE), d(STAFF_COUNT));
    let kept: Vec<Before> = (0..count).filter_map(|i| remember(table + i * STAFF_SIZE)).collect();
    let original: unsafe extern "C" fn() = core::mem::transmute(DAILY);
    original();
    for before in &kept {
        restore(before);
    }
    volta::day();
}

unsafe extern "thiscall" fn training(this: usize, person: usize, deltas: usize) {
    read();
    let before = remember(person);
    let original: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(TRAINING);
    original(this, person, deltas);
    if let Some(before) = before {
        restore(&before);
    }
}

unsafe extern "C" fn physio_rating(non_player: usize, value: i8) -> i8 {
    let original: unsafe extern "C" fn(usize, i8) -> i8 = core::mem::transmute(RATING);
    read();
    let rating = original(non_player, value);
    if PHYSIO_CAP > 0 {
        rating.min(PHYSIO_CAP)
    } else {
        rating
    }
}

/// Reads the settings again if tweaks.cfg was saved.
unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    let was_on = group.any() || OVER_20 || PHYSIO_CAP > 0;
    *group = escolha::Group::new();
    (OVER_20, PHYSIO_CAP) = (false, 0);
    for (k, v) in &pairs {
        match k.as_str() {
            "attribute_freeze" => {
                group.human = v == "human";
                group.all = v == "all";
            }
            "keep_attributes_over_20" => OVER_20 = v == "on",
            "physio_heal_cap" => PHYSIO_CAP = v.parse::<u32>().map_or(0, |n| n.min(35) as i8),
            key if key.starts_with("attribute_freeze_") => group.key(key, v),
            _ => {}
        }
    }
    if group.any() || OVER_20 || PHYSIO_CAP > 0 || was_on {
        registro::linha(&format!(
            "attribute freeze: {}; keep over 20 {}; physio heal cap {}",
            group.summary(),
            if OVER_20 { "on" } else { "off" },
            { PHYSIO_CAP }
        ));
    }
}

pub(crate) unsafe fn instalar() {
    if chamada::vai_para(DAILY_CALL, DAILY) && chamada::vai_para(TRAINING_CALL, TRAINING) {
        chamada::trocar(DAILY_CALL, daily as *const () as usize);
        chamada::trocar(TRAINING_CALL, training as *const () as usize);
    } else {
        registro::linha("attribute freeze / holiday_return: the development or training calls differ from 3.9.68; off");
    }
    if PHYSIO_CALLS.iter().all(|&at| chamada::vai_para(at, RATING)) {
        for at in PHYSIO_CALLS {
            chamada::trocar(at, physio_rating as *const () as usize);
        }
    } else {
        registro::linha("physio heal cap: the injury calls differ from 3.9.68; off");
    }
    read();
}
