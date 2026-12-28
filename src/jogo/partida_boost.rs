//! `match_boost`, `match_boost_players`, `match_boost_clubs`, `match_boost_value`: in-match attributes for chosen
//! players. The profile, the value and everything saved about the attributes stay as they are.
//!
//! MATCH_PLAYER::calc_ratings (0x6eecb0) first calls calc_match_attributes (0x6ec010), which builds the float copies
//! of the attributes the engine plays with (match player +0x71..+0xf5), and only then derives the roll bytes and the
//! 63 move skills from them. That one call is redirected here, so what we raise flows into everything derived.
//!
//! One number for every attribute would hurt: the engine stores some on smaller scales, rolls random(20 - value) with
//! others and keeps some results in a signed byte. So each has its own ceiling, an attribute is never lowered, and
//! aggression and flair are left alone.

use super::*;

const CALL: usize = 0x6eecb9; // calc_ratings' call of calc_match_attributes
const ATTRIBUTES: usize = 0x6ec010;

static mut HUMAN: bool = false;
static mut PLAYERS: Vec<String> = Vec::new();
static mut CLUBS: Vec<String> = Vec::new();
static mut VALUE: f32 = 45.0;

/// (tweaks.cfg key, match player offset, automatic target, hard maximum). Automatic f32::MAX = `match_boost_value`,
/// 0 = left alone. The maximums are where the engine starts to misbehave.
const ATTRIBUTE_TABLE: [(&str, usize, f32, f32); 34] = [
    ("match_boost_anticipation", 0x7d, f32::MAX, 120.0),
    ("match_boost_creativity", 0xf1, 20.0, 30.0),
    ("match_boost_crossing", 0x8d, f32::MAX, 120.0),
    ("match_boost_decisions", 0x91, 18.0, 18.0),
    ("match_boost_dribbling", 0x95, f32::MAX, 120.0),
    ("match_boost_finishing", 0x99, f32::MAX, 120.0),
    ("match_boost_handling", 0xa5, f32::MAX, 120.0),
    ("match_boost_heading", 0xa9, f32::MAX, 120.0),
    ("match_boost_long_shots", 0xb1, f32::MAX, 120.0),
    ("match_boost_marking", 0xb5, f32::MAX, 120.0),
    ("match_boost_off_the_ball", 0xb9, f32::MAX, 120.0),
    ("match_boost_one_on_ones", 0xbd, f32::MAX, 120.0),
    ("match_boost_passing", 0xc5, f32::MAX, 120.0),
    ("match_boost_penalties", 0xc9, f32::MAX, 120.0),
    ("match_boost_positioning", 0xcd, f32::MAX, 120.0),
    ("match_boost_reflexes", 0xd1, f32::MAX, 120.0),
    ("match_boost_tackling", 0xdd, f32::MAX, 120.0),
    ("match_boost_throw_ins", 0xe9, f32::MAX, 120.0),
    ("match_boost_acceleration", 0x71, 13.5, 17.0),
    ("match_boost_pace", 0xc1, 13.5, 17.0),
    ("match_boost_agility", 0x79, 10.2, 20.0),
    ("match_boost_balance", 0x81, 10.2, 20.0),
    ("match_boost_bravery", 0x85, 10.2, 20.0),
    ("match_boost_corners", 0x89, 10.2, 20.0),
    ("match_boost_set_pieces", 0xa1, 11.6, 20.0),
    ("match_boost_strength", 0xd9, 10.2, 20.0),
    ("match_boost_jumping", 0xad, 20.0, 30.0),
    ("match_boost_stamina", 0xd5, 20.0, 23.0),
    ("match_boost_teamwork", 0xe1, 20.0, 30.0),
    ("match_boost_technique", 0xe5, 20.0, 40.0),
    ("match_boost_work_rate", 0xf5, 20.0, 30.0),
    ("match_boost_versatility", 0xed, 20.0, 27.0),
    ("match_boost_aggression", 0x75, 0.0, 19.0),
    ("match_boost_flair", 0x9d, 0.0, 25.0),
];

/// The per-attribute keys: 0 = automatic, -1 = leave it alone, else the value.
static mut OWN: [f32; 34] = [0.0; 34];

/// The zero-terminated Latin-1 string at `at`, lower case.
unsafe fn text(at: usize, max: usize) -> String {
    if at < 0x10000 || at >= 0xffff_0000 {
        return String::new();
    }
    core::slice::from_raw_parts(at as *const u8, max).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>().trim().to_lowercase()
}

unsafe fn chosen(player: usize) -> bool {
    let club = d(player + 0xf9);
    if club >= 0x10000 {
        // the managers are the last 16 staff: a club managed by one of them is a human's
        let manager = d(club + 0xcf);
        if HUMAN && manager >= 0x10000 && d(manager) + 16 >= d(0xae2364) {
            return true;
        }
        if !CLUBS.is_empty() {
            let (long, short) = (text(club + 4, 51), text(club + 0x38, 26));
            if CLUBS.iter().any(|c| *c == long || *c == short) {
                return true;
            }
        }
    }
    let staff = d(player + 0x69);
    if PLAYERS.is_empty() || staff < 0x10000 {
        return false;
    }
    // the person's first, second and common name records; each starts with the text
    let (first, second, common) = (text(d(staff + 4), 50), text(d(staff + 8), 50), text(d(staff + 0xc), 50));
    let full = format!("{first} {second}");
    PLAYERS.iter().any(|p| *p == full || (!second.is_empty() && *p == second) || (!common.is_empty() && *p == common))
}

unsafe extern "thiscall" fn attributes(player: usize) {
    let original: unsafe extern "thiscall" fn(usize) = core::mem::transmute(ATTRIBUTES);
    original(player);
    if !chosen(player) {
        return;
    }
    let own = &*core::ptr::addr_of!(OWN);
    for (&(_, offset, automatic, maximum), &wanted) in ATTRIBUTE_TABLE.iter().zip(own) {
        let target = if wanted > 0.0 {
            wanted.min(maximum)
        } else if wanted < 0.0 {
            continue;
        } else {
            VALUE.min(automatic)
        };
        let at = (player + offset) as *mut f32;
        if core::ptr::read_unaligned(at) < target {
            core::ptr::write_unaligned(at, target);
        }
    }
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
            "match_boost" => HUMAN = v.trim() == "human",
            "match_boost_players" => PLAYERS = names(v),
            "match_boost_clubs" => CLUBS = names(v),
            "match_boost_value" => VALUE = v.trim().parse::<u32>().map_or(VALUE, |n| n.clamp(1, 120) as f32),
            key => {
                if let Some(i) = ATTRIBUTE_TABLE.iter().position(|a| a.0 == key) {
                    OWN[i] = v.trim().parse::<f32>().ok().filter(|n| n.is_finite()).unwrap_or(0.0);
                }
            }
        }
    }
    let (players, clubs) = (&*core::ptr::addr_of!(PLAYERS), &*core::ptr::addr_of!(CLUBS));
    if !HUMAN && players.is_empty() && clubs.is_empty() {
        return;
    }
    if !chamada::vai_para(CALL, ATTRIBUTES) {
        return registro::linha("match_boost: the match attribute calculation differs from 3.9.68; off");
    }
    chamada::trocar(CALL, attributes as *const () as usize);
    registro::linha(&format!("match boost: value {}, human {}, {} player(s), {} club(s)", { VALUE }, if HUMAN { "yes" } else { "no" }, players.len(), clubs.len()));
}
