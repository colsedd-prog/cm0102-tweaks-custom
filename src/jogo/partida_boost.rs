//! `match_boost`, `match_boost_players`, `match_boost_clubs`, `match_boost_value`: in-match attributes for chosen
//! players. The profile, the value and everything saved about the attributes stay as they are.
//!
//! MATCH_PLAYER::calc_ratings (0x6eecb0) first calls calc_match_attributes (0x6ec010), which builds the float copies
//! of the attributes the engine plays with (match player +0x71..+0xf5), and only then derives the roll bytes and the
//! 63 move skills from them. That one call is redirected here, so what we raise flows into everything derived.
//!
//! One number for every attribute would hurt: the engine stores some on smaller scales, rolls random(20 - value) with
//! others and keeps some results in a signed byte. So each has its own ceiling (`match_boost_limits = off` lifts it
//! for typed values, up to 120), an attribute is only lowered with
//! `match_boost_mode = set` and a value typed for it, and aggression and flair are left alone unless typed.

use super::*;

const CALL: usize = 0x6eecb9; // calc_ratings' call of calc_match_attributes
const ATTRIBUTES: usize = 0x6ec010;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut GROUP: escolha::Group = escolha::Group::new();
static mut VALUE: f32 = 45.0;
static mut EXACT: bool = false; // match_boost_mode = set: typed per-attribute values may also lower
static mut LIMITS: bool = true; // match_boost_limits = off: typed values are not cut at the maximums

/// (tweaks.cfg key, match player offset, automatic target, hard maximum). Automatic f32::MAX = `match_boost_value`,
/// 0 = left alone. The maximums are where the engine starts to misbehave.
const ATTRIBUTE_TABLE: [(&str, usize, f32, f32); 34] = [
    ("match_boost_anticipation", 0x7d, f32::MAX, 120.0),
    ("match_boost_creativity", 0xf1, 20.0, 30.0),
    ("match_boost_crossing", 0x8d, f32::MAX, 120.0),
    ("match_boost_decisions", 0x91, 18.0, 18.0),
    ("match_boost_dribbling", 0x95, f32::MAX, 120.0),
    ("match_boost_finishing", 0x99, 30.0, 120.0),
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

/// Is `name` (the part after `match_boost_`) one of the attributes?
pub(crate) fn is_attribute(name: &str) -> bool {
    ATTRIBUTE_TABLE.iter().any(|a| &a.0["match_boost_".len()..] == name)
}

/// The per-attribute keys: 0 = automatic, -1 = leave it alone, else the value.
static mut OWN: [f32; 34] = [0.0; 34];

unsafe extern "thiscall" fn attributes(player: usize) {
    let original: unsafe extern "thiscall" fn(usize) = core::mem::transmute(ATTRIBUTES);
    original(player);
    boost(player);
    fraqueza::attributes(player, ATTRIBUTE_TABLE.iter().map(|a| (&a.0["match_boost_".len()..], a.1))); // after the boost: weakening wins
}

unsafe fn boost(player: usize) {
    read();
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    if !group.any() || !group.in_competition(player) || !group.has(d(player + 0x69), d(player + 0xf9), "match boost") {
        return;
    }
    let own = &*core::ptr::addr_of!(OWN);
    for (&(_, offset, automatic, maximum), &wanted) in ATTRIBUTE_TABLE.iter().zip(own) {
        let target = if wanted > 0.0 {
            wanted.min(if LIMITS { maximum } else { 120.0 })
        } else if wanted < 0.0 {
            continue;
        } else {
            VALUE.min(automatic)
        };
        let at = (player + offset) as *mut f32;
        if core::ptr::read_unaligned(at) < target || (EXACT && wanted > 0.0) {
            core::ptr::write_unaligned(at, target);
        }
    }
}

/// Reads the settings again if tweaks.cfg was saved.
unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    let own = &mut *core::ptr::addr_of_mut!(OWN);
    let was_on = group.any();
    *group = escolha::Group::new();
    *own = [0.0; 34];
    VALUE = 45.0;
    EXACT = false;
    LIMITS = true;
    for (k, v) in &pairs {
        match k.as_str() {
            "match_boost" => group.human = v == "human",
            "match_boost_mode" => EXACT = v == "set",
            "match_boost_limits" => LIMITS = v != "off",
            "match_boost_value" => VALUE = v.parse::<u32>().map_or(VALUE, |n| n.clamp(1, 120) as f32),
            key => {
                if let Some(i) = ATTRIBUTE_TABLE.iter().position(|a| a.0 == key) {
                    own[i] = v.parse::<f32>().ok().filter(|n| n.is_finite()).unwrap_or(0.0);
                } else if key.starts_with("match_boost_") {
                    group.key(key, v);
                }
            }
        }
    }
    if group.any() || was_on {
        registro::linha(&format!("match boost: value {}, {}", { VALUE }, group.summary()));
    }
}

pub(crate) unsafe fn instalar() {
    if !chamada::vai_para(CALL, ATTRIBUTES) {
        return registro::linha("match_boost: the match attribute calculation differs from 3.9.68; off");
    }
    chamada::trocar(CALL, attributes as *const () as usize);
    read();
}
