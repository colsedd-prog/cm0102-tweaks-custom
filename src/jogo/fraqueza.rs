//! `weaken_*`: chosen teams or players play matches in poor condition, with low morale and, if asked, with reduced
//! attributes. Nothing in the save is edited before the match, so the computer still picks its normal team: it never
//! sees the numbers when it chooses. Read again whenever tweaks.cfg is saved.
//!
//! Condition and morale are set right after MATCH_PLAYER::setup (0x6eaea0): condition (match player +0x4d, ceiling
//! +0x51, 0 to 10000) and morale (+0x17, 1 to 20). The attribute percentage is applied where match boost applies its
//! values, after it (see partida_boost.rs).

use super::*;

const CALL: usize = 0x6e0dde; // the only call of MATCH_PLAYER::setup
const SETUP: usize = 0x6eaea0;
const STAFF_COUNT: usize = 0xae2364;
const ENGINE_FIXTURE: usize = 0x4792;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut GROUP: escolha::Group = escolha::Group::new();
static mut OPPONENTS: bool = false;
static mut CONDITION: u32 = 65; // percent, 0 = leave it
static mut MORALE: u32 = 1; // 1 to 20, 0 = leave it
static mut ATTRIBUTES: u32 = 100; // percent of each in-match attribute
/// `weaken_<attribute>` = n: that in-match attribute is at most n (a negative match boost for the weakened only).
static mut CAPS: Vec<(String, f32)> = Vec::new();
static mut REPORTED: Vec<(usize, u32)> = Vec::new(); // (club, game day) already logged

unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    let was_on = group.any() || OPPONENTS;
    *group = escolha::Group::new();
    (OPPONENTS, CONDITION, MORALE, ATTRIBUTES) = (false, 65, 1, 100);
    let caps = &mut *core::ptr::addr_of_mut!(CAPS);
    caps.clear();
    for (k, v) in &pairs {
        match k.as_str() {
            "weaken_opponents" => OPPONENTS = v == "on",
            "weaken_condition" => CONDITION = v.parse::<u32>().map_or(CONDITION, |n| n.min(100)),
            "weaken_morale" => MORALE = v.parse::<u32>().map_or(MORALE, |n| n.min(20)),
            "weaken_attributes" => ATTRIBUTES = v.parse::<u32>().map_or(ATTRIBUTES, |n| n.clamp(10, 100)),
            key if key.starts_with("weaken_") => {
                let name = &key["weaken_".len()..];
                if partida_boost::is_attribute(name) {
                    if let Some(cap) = v.parse::<f32>().ok().filter(|n| *n >= 1.0) {
                        caps.retain(|c| c.0 != name);
                        caps.push((name.to_string(), cap));
                    }
                } else {
                    group.key(key, v);
                }
            }
            _ => {}
        }
    }
    if group.any() || OPPONENTS || was_on {
        registro::linha(&format!(
            "weaken: opponents {}, {}; condition {}, morale {}, attributes {}%",
            if OPPONENTS { "on" } else { "off" },
            group.summary(),
            { CONDITION },
            { MORALE },
            { ATTRIBUTES }
        ));
    }
}

/// Is this club managed by a human? The managers are the last 16 staff.
unsafe fn human(club: usize) -> bool {
    if club < 0x10000 {
        return false;
    }
    let manager = d(club + 0xcf);
    manager >= 0x10000 && d(manager) + 16 >= d(STAFF_COUNT)
}

/// Is this match player one to weaken?
unsafe fn chosen(player: usize) -> bool {
    let group = &mut *core::ptr::addr_of_mut!(GROUP);
    if !group.any() && !OPPONENTS || !group.in_competition(player) {
        return false;
    }
    let (person, club) = (d(player + 0x69), d(player + 0xf9));
    if group.has(person, club, "weaken") {
        return true;
    }
    if !OPPONENTS || human(club) {
        return false;
    }
    let engine = d(player + 0x19e);
    let fixture = if engine < 0x10000 { 0 } else { d(engine + ENGINE_FIXTURE) };
    if fixture < 0x10000 {
        return false;
    }
    let other = d(fixture + if b(player + 0x27) == 0 { 0x20 } else { 0x1c });
    human(other) && group.passes(person)
}

/// The attribute percentage and the per-attribute limits, on the float attributes (name, offset) of a match player.
pub(crate) unsafe fn attributes(player: usize, list: impl Iterator<Item = (&'static str, usize)>) {
    read();
    let caps = &*core::ptr::addr_of!(CAPS);
    if (ATTRIBUTES >= 100 && caps.is_empty()) || !chosen(player) {
        return;
    }
    let share = ATTRIBUTES.min(100) as f32 / 100.0;
    for (name, offset) in list {
        let at = (player + offset) as *mut f32;
        let value = core::ptr::read_unaligned(at);
        let mut new = value * share;
        if let Some(c) = caps.iter().find(|c| c.0 == name) {
            new = new.min(c.1);
        }
        // never below 1 (or what it already was): the engine draws random numbers from these
        core::ptr::write_unaligned(at, new.max(value.min(1.0)));
    }
}

unsafe extern "thiscall" fn setup(player: usize, engine: usize, person: usize, side: u32, index: u32, slot: u32) {
    let original: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32) = core::mem::transmute(SETUP);
    original(player, engine, person, side, index, slot);
    read();
    if !chosen(player) {
        return;
    }
    if CONDITION > 0 {
        let value = (CONDITION * 100) as f32;
        core::ptr::write_unaligned((player + 0x4d) as *mut f32, value);
        core::ptr::write_unaligned((player + 0x51) as *mut f32, value);
    }
    if MORALE > 0 {
        *((player + 0x17) as *mut u8) = MORALE as u8;
    }
    let (club, today) = (d(player + 0xf9), (w(0xae2c92) as u32) << 16 | w(0xae2c90) as u16 as u32);
    let reported = &mut *core::ptr::addr_of_mut!(REPORTED);
    if !reported.contains(&(club, today)) {
        if reported.len() > 200 {
            reported.clear();
        }
        reported.push((club, today));
        registro::linha(&format!("weaken: applied in a match to {}", escolha::club_name(club)));
    }
}

pub(crate) unsafe fn instalar() {
    if !chamada::vai_para(CALL, SETUP) {
        return registro::linha("weaken: the match player setup differs from 3.9.68; off");
    }
    chamada::trocar(CALL, setup as *const () as usize);
    read();
}
