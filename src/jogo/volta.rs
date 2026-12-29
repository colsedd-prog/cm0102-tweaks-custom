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
static mut MODE: u8 = 0; // 0 off, 1 before a match, 2 after a match, 3 on a date, 4 a matchday of any team
static mut MATCH: u8 = 1; // 0 any, 1 competitive, 2 league, 3 cup, 4 continental
static mut DATE: Option<(u16, u16)> = None; // (year, day of year from 0)
static mut COMPETITION: String = String::new(); // matchday: only this competition (lower case, "" = any)
static mut SCREEN: bool = false; // holiday_screen: the rows on "Go on holiday ?"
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
    (MODE, MATCH, DATE, SCREEN) = (0, 1, None, false);
    (*core::ptr::addr_of_mut!(COMPETITION)).clear();
    for (k, v) in &pairs {
        match k.as_str() {
            "holiday_return" => MODE = match v.as_str() { "before_match" => 1, "after_match" => 2, "date" => 3, "matchday" => 4, _ => 0 },
            "holiday_return_match" => MATCH = match v.as_str() { "any" => 0, "league" => 2, "cup" => 3, "continental" => 4, _ => 1 },
            "holiday_return_date" => DATE = date(v),
            "holiday_return_competition" => COMPETITION = v.to_lowercase(),
            "holiday_screen" => SCREEN = v == "on",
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

/// The club's first unplayed fixture in the next 30 days, 0 if none.
pub(crate) unsafe fn next_fixture(club: usize) -> usize {
    let today = (w(0xae2c92) as u16, w(0xae2c90) as u16);
    for ahead in 0..30 {
        let day = after(today, ahead);
        let found = fixtures_of(club, day, day);
        if let Some(&f) = found.iter().find(|&&f| b(f + 0x43) as u8 == 0xff) {
            return f;
        }
    }
    0
}

fn after((year, day): (u16, u16), days: u16) -> (u16, u16) {
    let length = if leap(year) { 366 } else { 365 };
    if day + days < length { (year, day + days) } else { (year + 1, day + days - length) }
}

/// The club's first-team fixtures between two dates.
unsafe fn fixtures_of(club: usize, from: (u16, u16), to: (u16, u16)) -> Vec<usize> {
    let new: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(0x68d020usize);
    let drop: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x68d040usize);
    #[allow(clippy::type_complexity)]
    let find: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, usize, u32, u32, u32) -> u32 = core::mem::transmute(FIND_FIXTURES);
    let mut list = [0u8; 0x10];
    let list = list.as_mut_ptr() as usize;
    new(list);
    find(d(FIXTURE_MANAGER) as usize, from.1 as u32, from.0 as u32, to.1 as u32, to.0 as u32, d(club) as u32, list, u32::MAX, -2i32 as u32, 1);
    let found = walk(list);
    drop(list);
    found
}

unsafe fn walk(list: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let mut node = d(list + 2) as usize;
    while node >= 0x10000 && found.len() < 2000 {
        let fixture = d(node) as usize;
        if fixture >= 0x10000 {
            found.push(fixture);
        }
        node = d(node + 6) as usize;
    }
    found
}

/// Every unplayed fixture of the wanted type on one day, in all calendars.
unsafe fn everyones(day: (u16, u16)) -> Vec<usize> {
    let calendar: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32) -> usize = core::mem::transmute(0x5abf10usize);
    let fixtures = d(FIXTURE_MANAGER) as usize;
    let mut found = Vec::new();
    if fixtures < 0x10000 {
        return found;
    }
    // only years the game already holds
    let next = d(fixtures + 0x112c) as usize;
    let held = w(fixtures + 0x1130) as u16 == day.0 || next >= 0x10000 && w(next + 0x1130) as u16 == day.0;
    if !held {
        return found;
    }
    for slice in 0..3 {
        for kind in 0..8 {
            let list = calendar(fixtures, day.0 as u32, day.1 as u32, slice, kind);
            if list >= 0x10000 {
                found.extend(walk(list).into_iter().filter(|&f| b(f + 0x43) as u8 == 0xff && wanted(b(f + 0x3a) as u8, MATCH)));
            }
        }
    }
    found
}

/// The competition's name as the database has it ("" if unknown).
unsafe fn competition_name(fixture: usize) -> String {
    let id = d(fixture) as i32;
    let table = d(0xae23d0) as usize;
    if id < 0 || table < 0x10000 {
        return String::new();
    }
    let name = table + 107 * id as usize + 4;
    core::slice::from_raw_parts(name as *const u8, 50).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

unsafe fn matchday(today: (u16, u16), tomorrow: (u16, u16)) -> bool {
    let only = &*core::ptr::addr_of!(COMPETITION);
    [today, tomorrow].iter().any(|&day| everyones(day).iter().any(|&f| only.is_empty() || competition_name(f).to_lowercase() == *only))
}

/// The competitions of the wanted type with a match in the next 90 days, soonest first.
unsafe fn coming_competitions() -> Vec<String> {
    let today = (w(0xae2c92) as u16, w(0xae2c90) as u16);
    let mut names: Vec<String> = Vec::new();
    for ahead in 0..90 {
        for f in everyones(after(today, ahead)) {
            let name = competition_name(f);
            if !name.is_empty() && !names.contains(&name) && names.len() < 60 {
                names.push(name);
            }
        }
    }
    names
}

// ---------- the rows on "Go on holiday ?" ----------

const SHOW_CALL: usize = 0x6b2d66; // push 0x6b3440 (input), push 0x6b2d80 (build)
const SHOW_BYTES: [u8; 10] = [0x68, 0x40, 0x34, 0x6b, 0x00, 0x68, 0x80, 0x2d, 0x6b, 0x00];
const BUTTON_ID: u16 = 0x7d3d;

unsafe fn save(key: &str, value: &str) {
    if let Err(e) = botoes::set(key, value) {
        registro::linha(&format!("holiday_screen: could not write tweaks.cfg ({e})"));
    }
}

fn date_of((year, day): (u16, u16)) -> String {
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let (mut month, mut left) = (0, day);
    while month < 11 && left >= months[month] {
        left -= months[month];
        month += 1;
    }
    format!("{:02}/{:02}/{year}", left + 1, month + 1)
}

/// One day earlier or later.
fn step((year, day): (u16, u16), by: i32) -> (u16, u16) {
    let (mut year, mut day) = (year, day as i32 + by);
    while day < 0 {
        year -= 1;
        day += if leap(year) { 366 } else { 365 };
    }
    while day >= if leap(year) { 366 } else { 365 } {
        day -= if leap(year) { 366 } else { 365 };
        year += 1;
    }
    (year, day as u16)
}

unsafe fn rows() {
    read();
    if !SCREEN {
        return;
    }
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize;
    #[allow(clippy::type_complexity)]
    let area: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, *const u8, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55fba0usize);
    #[allow(clippy::type_complexity)]
    let label: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8) -> usize =
        core::mem::transmute(0x804100usize);
    #[allow(clippy::type_complexity)]
    let button: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize) -> usize =
        core::mem::transmute(0x8040a0usize);
    let (light, yellow) = (w(0xae3154) as u16 as usize, w(0xaebdec) as u16 as usize);
    let green = w(0xae317e) as u16 as usize;
    let row = |top: usize, weights: &[u8]| {
        area(display, 150, top, 700, top + 24, weights.len(), weights.as_ptr(), 1, 0, 1, 0, usize::MAX) & 0xffff
    };
    let text = |area: usize, column: usize, colour: usize, t: &str| {
        let t = format!("{t}\0");
        label(0xb74450, area, column, 0, 1, 0, 1, 3, colour, t.as_ptr());
    };
    let click = |area: usize, column: usize, t: &str, data: usize| {
        let t = format!("{t}\0");
        button(0xb74450, area, column, 0, 1, green, 0xc, 2, yellow, t.as_ptr(), BUTTON_ID as usize, data);
    };
    static FIRST: [u8; 3] = [22, 45, 33];
    let first = row(468, &FIRST);
    text(first, 0, light, "Come back");
    click(first, 1, match MODE { 1 => "Before my match", 2 => "After my match", 3 => "On a date", 4 => "Matchday (any team)", _ => "When I choose" }, 0);
    if MODE == 3 {
        static DATES: [u8; 6] = [22, 30, 12, 12, 12, 12];
        let second = row(496, &DATES);
        text(second, 0, light, "Date");
        text(second, 1, yellow, &DATE.map_or("None".to_string(), date_of));
        for (i, t) in ["-7", "-1", "+1", "+7"].iter().enumerate() {
            click(second, 2 + i, t, 3 + i);
        }
    } else if MODE != 0 {
        click(first, 2, match MATCH { 0 => "Any match", 2 => "League", 3 => "Domestic cup", 4 => "Continental", _ => "Competitive" }, 1);
        if MODE == 4 {
            static WIDE: [u8; 2] = [22, 78];
            let second = row(496, &WIDE);
            text(second, 0, light, "Competition");
            let only = &*core::ptr::addr_of!(COMPETITION);
            click(second, 1, if only.is_empty() { "Any of that type" } else { only }, 2);
        }
    }
}

unsafe fn pressed(data: usize) {
    match data {
        0 => {
            MODE = (MODE + 1) % 5;
            save("holiday_return", ["off", "before_match", "after_match", "date", "matchday"][MODE as usize]);
        }
        1 => {
            MATCH = (MATCH + 1) % 5;
            (*core::ptr::addr_of_mut!(COMPETITION)).clear();
            save("holiday_return_match", ["any", "competitive", "league", "cup", "continental"][MATCH as usize]);
            save("holiday_return_competition", "");
        }
        2 => {
            let names = coming_competitions();
            let only = &mut *core::ptr::addr_of_mut!(COMPETITION);
            // any -> first -> ... -> last -> any
            let next = match names.iter().position(|n| n.to_lowercase() == *only) {
                Some(i) => names.get(i + 1),
                None => names.first(),
            };
            let name = next.cloned().unwrap_or_default();
            *only = name.to_lowercase();
            save("holiday_return_competition", &name);
        }
        3..=6 => {
            let today = (w(0xae2c92) as u16, w(0xae2c90) as u16);
            let mut date = step(DATE.unwrap_or(today), [-7, -1, 1, 7][data - 3]);
            if date <= today {
                date = step(today, 1);
            }
            DATE = Some(date);
            save("holiday_return_date", &date_of(date));
        }
        _ => {}
    }
}

unsafe extern "C" fn screen_build() {
    let original: unsafe extern "C" fn() = core::mem::transmute(0x6b2d80usize);
    original();
    rows();
}

unsafe extern "C" fn screen_input(index: i32) -> i32 {
    let i = index as i16;
    if SCREEN && i >= 0 {
        let widget = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize + 0xba966 + i as usize * 0x18c;
        if w(widget) as u16 == BUTTON_ID {
            pressed(d(widget + 0x40) as usize);
            return -11; // build the screen again
        }
    }
    let original: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(0x6b3440usize);
    original(index)
}

unsafe fn install_screen() {
    if core::slice::from_raw_parts(SHOW_CALL as *const u8, 10) != SHOW_BYTES {
        return registro::linha("holiday_screen: the holiday screen differs from 3.9.68; off");
    }
    for (at, to) in [(SHOW_CALL + 1, screen_input as *const () as usize), (SHOW_CALL + 6, screen_build as *const () as usize)] {
        let mut old = 0u32;
        crate::VirtualProtect(at as *mut c_void, 4, 0x40, &mut old);
        core::ptr::write_unaligned(at as *mut u32, to as u32);
        crate::VirtualProtect(at as *mut c_void, 4, old, &mut old);
    }
    crate::FlushInstructionCache(crate::GetCurrentProcess(), SHOW_CALL as *const c_void, 10);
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
            4 => matchday(today, tomorrow),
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
    install_screen();
    read();
    if START_CALLS.iter().all(|&at| chamada::vai_para(at, SET_ON_HOLIDAY)) {
        for at in START_CALLS {
            chamada::trocar(at, start as *const () as usize);
        }
    } else {
        registro::linha("holiday_return: the holiday start calls differ from 3.9.68; counting from the first day instead");
    }
}
