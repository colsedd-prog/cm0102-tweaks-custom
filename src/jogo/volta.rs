//! `holiday_return`, `holiday_return_match`, `holiday_return_date`: ends a human manager's holiday before or after a
//! match of his team, or on a date. Read again whenever tweaks.cfg is saved.
//!
//! The check runs once per game day, from the daily staff update (see atributos.rs).

use super::*;

const HUMANS: usize = 0xb63c98;
const FIXTURE_MANAGER: usize = 0xae2a58;
const FIND_FIXTURES: usize = 0x5acbe0;
const SET_ON_HOLIDAY: usize = 0x5fd2f0;
const START_CALLS: [usize; 3] = [0x7624ca, 0x76254c, 0x7625d1]; // where a holiday is started
const STAFF_TABLE: usize = 0xae23bc;
const STAFF_COUNT: usize = 0xae2364;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut MODE: u8 = 0; // 0 off, 1 before a match, 2 after a match, 3 on a date
static mut MATCH: u8 = 1; // 0 any, 1 competitive, 2 league, 3 cup, 4 continental
static mut DATE: Option<(u16, u16)> = None; // (year, day of year from 0)
/// Per human manager on holiday: the day it began (year, day) and the matches already played then.
static mut SINCE: [Option<((u16, u16), u32)>; 16] = [None; 16];

fn leap(year: u16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// "dd/mm/yyyy" (or with dots) as (year, day of year from 0).
fn date(v: &str) -> Option<(u16, u16)> {
    let mut parts = v.split(['/', '.', '-']).map(|p| p.trim().parse::<u16>().ok());
    let (day, month, year) = (parts.next()??, parts.next()??, parts.next()??);
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&month) || day == 0 || day > months[month as usize - 1] {
        return None;
    }
    Some((year, months[..month as usize - 1].iter().sum::<u16>() + day - 1))
}

unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    (MODE, MATCH, DATE) = (0, 1, None);
    for (k, v) in &pairs {
        match k.as_str() {
            "holiday_return" => MODE = match v.as_str() { "before_match" => 1, "after_match" => 2, "date" => 3, _ => 0 },
            "holiday_return_match" => MATCH = match v.as_str() { "any" => 0, "league" => 2, "cup" => 3, "continental" => 4, _ => 1 },
            "holiday_return_date" => DATE = date(v),
            _ => {}
        }
    }
    if MODE != 0 {
        registro::linha(&format!("holiday_return: mode {}, match type {}, date {}", { MODE }, { MATCH }, DATE.map_or("none".to_string(), |(y, d)| format!("day {d} of {y}"))));
    }
}

/// The fixture's category is one the settings ask for.
fn wanted(category: u8, filter: u8) -> bool {
    match filter {
        0 => true,
        1 => category != 1 && category != 9,
        2 => matches!(category, 2 | 5),
        3 => matches!(category, 4 | 6),
        _ => matches!(category, 7 | 8 | 23),
    }
}

/// (played, unplayed) matches of the club's first team, of the wanted type, between two dates (year, day).
unsafe fn matches_between(club: usize, from: (u16, u16), to: (u16, u16)) -> (u32, u32) {
    let new: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(0x68d020usize);
    let drop: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x68d040usize);
    #[allow(clippy::type_complexity)]
    let find: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, usize, u32, u32, u32) -> u32 = core::mem::transmute(FIND_FIXTURES);
    let mut list = [0u8; 0x10];
    let list = list.as_mut_ptr() as usize;
    new(list);
    find(d(FIXTURE_MANAGER) as usize, from.1 as u32, from.0 as u32, to.1 as u32, to.0 as u32, d(club) as u32, list, u32::MAX, -2i32 as u32, 1);
    let (mut played, mut unplayed) = (0, 0);
    let mut node = d(list + 2) as usize; // head; a node is data (+0) and next (+6)
    while node >= 0x10000 {
        let fixture = d(node) as usize;
        if fixture >= 0x10000 && wanted(b(fixture + 0x3a) as u8, MATCH) {
            if b(fixture + 0x43) as u8 == 0xff {
                unplayed += 1;
            } else {
                played += 1;
            }
        }
        node = d(node + 6) as usize;
    }
    drop(list);
    (played, unplayed)
}

/// Looks at every human manager; `decide` is false at the moment a holiday starts.
unsafe fn look(decide: bool) {
    read();
    let humans = d(HUMANS) as usize;
    if humans < 0x10000 {
        return;
    }
    let today = (w(0xae2c92) as u16, w(0xae2c90) as u16);
    let tomorrow = if today.1 >= 364 { (today.0 + 1, 0) } else { (today.0, today.1 + 1) };
    let (records, count) = (d(humans) as usize, (d(humans + 4) as usize).min(16));
    for i in 0..count {
        let on = records >= 0x10000 && d(records + i * 0xa6ef + 0x9a01) != 0;
        if !on || MODE == 0 {
            SINCE[i] = None;
            continue;
        }
        let manager = d(STAFF_TABLE) as usize + 0x6e * (d(STAFF_COUNT) as usize - 16 + i);
        let mut team = d(manager + 0x39) as usize;
        if team < 0x10000 {
            team = d(manager + 0x24) as usize; // no club: the national team
        }
        let has_team = team >= 0x10000;
        let since = match SINCE[i] {
            Some(since) => since,
            None => {
                let played = if has_team { matches_between(team, today, today).0 } else { 0 };
                SINCE[i] = Some((today, played));
                (today, played)
            }
        };
        if !decide {
            continue;
        }
        let back = match MODE {
            1 => has_team && matches_between(team, today, tomorrow).1 > 0,
            2 => has_team && matches_between(team, since.0, today).0 > since.1,
            _ => DATE.is_some_and(|date| date > since.0 && today >= date),
        };
        if back {
            ferias::end_holiday(manager);
            SINCE[i] = None;
            registro::linha(&format!("holiday_return: holiday ended on day {} of {}", today.1, today.0));
        }
    }
}

/// Once per game day.
pub(crate) unsafe fn day() {
    look(true);
}

/// set_on_holiday (thiscall, holiday, manager, ret 8) at the calls that start a holiday.
unsafe extern "thiscall" fn start(this: usize, holiday: u32, manager: usize) {
    let original: unsafe extern "thiscall" fn(usize, u32, usize) = core::mem::transmute(SET_ON_HOLIDAY);
    original(this, holiday, manager);
    look(false);
}

pub(crate) unsafe fn instalar() {
    if START_CALLS.iter().all(|&at| chamada::vai_para(at, SET_ON_HOLIDAY)) {
        for at in START_CALLS {
            chamada::trocar(at, start as *const () as usize);
        }
    } else {
        registro::linha("holiday_return: the holiday start calls differ from 3.9.68; counting from the first day instead");
    }
}
