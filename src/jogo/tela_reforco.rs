//! `boost_screen`: the match boost on a screen of the game, opened from the Action menu of any profile ("Match boost
//! screen"). General tab: on/off, the value, how typed values count, the maximums, squad, grey players, the person the
//! screen was opened from and who is chosen. Attributes tab: a - value + row for each of the 34 attributes.
//! What is changed is a draft: Ok writes it to tweaks.cfg (the match boost reads it again), Cancel drops it.

use super::*;

const PUSH_SCREEN: usize = 0x7fe600;

// widget ids
const TAB: u16 = 0x7d40;
const STEP: u16 = 0x7d41;
const LESS: u16 = 0x7d42; // data: the attribute
const VALUE: u16 = 0x7d43;
const MORE: u16 = 0x7d44;
const ROW: u16 = 0x7d45; // data: the General row
const ROW_LESS: u16 = 0x7d46;
const ROW_MORE: u16 = 0x7d47;
const DROP_PLAYER: u16 = 0x7d48; // data: its place in the list
const DROP_CLUB: u16 = 0x7d49;
const OK: u16 = 0x7d4a;
const CANCEL: u16 = 0x7d4b;
const CLEAR: u16 = 0x7d4c;
const FIRST_ID: u16 = TAB;
const LAST_ID: u16 = CLEAR;

/// (key after `match_boost_`, label, automatic target: MAX = the boost value, 0 = left alone), in the order shown.
const ATTRIBUTES: [(&str, &str, f32); 34] = [
    ("acceleration", "Acceleration", 13.5), ("aggression", "Aggression", 0.0), ("agility", "Agility", 10.2),
    ("anticipation", "Anticipation", f32::MAX), ("balance", "Balance", 10.2), ("bravery", "Bravery", 10.2),
    ("corners", "Corners", 10.2), ("creativity", "Creativity", 20.0), ("crossing", "Crossing", f32::MAX),
    ("decisions", "Decisions", 18.0), ("dribbling", "Dribbling", f32::MAX), ("finishing", "Finishing", 30.0),
    ("flair", "Flair", 0.0), ("handling", "Handling", f32::MAX), ("heading", "Heading", f32::MAX),
    ("jumping", "Jumping", 20.0), ("long_shots", "Long Shots", f32::MAX), ("marking", "Marking", f32::MAX),
    ("off_the_ball", "Off The Ball", f32::MAX), ("one_on_ones", "One On Ones", f32::MAX), ("pace", "Pace", 13.5),
    ("passing", "Passing", f32::MAX), ("penalties", "Penalties", f32::MAX), ("positioning", "Positioning", f32::MAX),
    ("reflexes", "Reflexes", f32::MAX), ("set_pieces", "Set Pieces", 11.6), ("stamina", "Stamina", 20.0),
    ("strength", "Strength", 10.2), ("tackling", "Tackling", f32::MAX), ("teamwork", "Teamwork", 20.0),
    ("technique", "Technique", 20.0), ("throw_ins", "Throw Ins", f32::MAX), ("versatility", "Versatility", 20.0),
    ("work_rate", "Work Rate", 20.0),
];

/// (key, value when tweaks.cfg has none)
const SETTINGS: [(&str, &str); 8] = [
    ("match_boost", "off"), ("match_boost_value", "45"), ("match_boost_mode", "raise"), ("match_boost_limits", "on"),
    ("match_boost_squad", "all"), ("match_boost_grey", "on"), ("match_boost_players", ""), ("match_boost_clubs", ""),
];

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut ON: bool = false;
/// (key, what tweaks.cfg had, the draft)
static mut DRAFT: Vec<(String, String, String)> = Vec::new();
static mut ATTRIBUTE_TAB: bool = false;
static mut STEP_BY: i32 = 1;
/// the person whose profile the screen was opened from: (id, name)
static mut PERSON: (usize, String) = (0, String::new());

pub(crate) unsafe fn on() -> bool {
    if let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() {
        ON = pairs.iter().any(|(k, v)| k == "boost_screen" && v == "on");
    }
    ON
}

unsafe fn draft() -> &'static mut Vec<(String, String, String)> {
    &mut *core::ptr::addr_of_mut!(DRAFT)
}

unsafe fn get(key: &str) -> String {
    draft().iter().find(|d| d.0 == key).map_or(String::new(), |d| d.2.clone())
}

unsafe fn put(key: &str, value: String) {
    if let Some(d) = draft().iter_mut().find(|d| d.0 == key) {
        d.2 = value;
    }
}

/// Opens the screen on top of the profile.
pub(crate) unsafe fn open(person: usize) {
    *core::ptr::addr_of_mut!(PERSON) = if person >= 0x10000 && d(person + 0x61) != 0 {
        (d(person) as usize, botoes::name(person))
    } else {
        (0, String::new())
    };
    let list = draft();
    list.clear();
    let attributes = ATTRIBUTES.iter().map(|a| (format!("match_boost_{}", a.0), "0"));
    for (key, default) in SETTINGS.iter().map(|&(k, v)| (k.to_string(), v)).chain(attributes) {
        let value = botoes::value(&key).unwrap_or_else(|| default.to_string());
        list.push((key, value.clone(), value));
    }
    ATTRIBUTE_TAB = false;
    let push: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize) = core::mem::transmute(PUSH_SCREEN);
    push(0xb74450, build as *const () as usize, input as *const () as usize, 1, 0, 0);
}

// ---------- drawing ----------

unsafe fn colour(at: usize) -> usize {
    w(at) as u16 as usize
}

struct Area(usize);

impl Area {
    unsafe fn new(rect: [usize; 4], columns: &[u8], rows: usize, style: usize) -> Area {
        #[allow(clippy::type_complexity)]
        let f: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, *const u8, usize, usize, usize, usize, usize) -> usize =
            core::mem::transmute(0x55fba0usize);
        let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize;
        let weights = if columns.len() > 1 { columns.as_ptr() } else { core::ptr::null() };
        Area(f(display, rect[0], rect[1], rect[2], rect[3], columns.len(), weights, rows, 0, 1, 0, usize::MAX) & 0xffff)
    }

    unsafe fn text(&self, column: usize, row: usize, ink: usize, text: &str) {
        #[allow(clippy::type_complexity)]
        let f: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8) -> usize =
            core::mem::transmute(0x804100usize);
        let text = format!("{text}\0");
        f(0xb74450, self.0, column, row, 1, 0, 1, 2, ink, text.as_ptr());
    }

    /// A button; `raised` draws it as a box.
    unsafe fn button(&self, column: usize, row: usize, raised: bool, ink: usize, text: &str, id: u16, data: usize) {
        #[allow(clippy::type_complexity)]
        let f: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize) -> usize =
            core::mem::transmute(0x8040a0usize);
        let text = format!("{text}\0");
        f(0xb74450, self.0, column, row, if raised { 0x30 } else { 1 }, colour(0xae317e), 0xc, 2, ink, text.as_ptr(), id as usize, data);
    }
}

/// "45", "13.5"
fn number(v: f32) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") }
}

/// What an attribute's setting means: (text, is it a typed value).
unsafe fn shown(i: usize) -> (String, bool) {
    let (key, _, automatic) = ATTRIBUTES[i];
    let typed: f32 = get(&format!("match_boost_{key}")).parse().unwrap_or(0.0);
    if typed > 0.0 {
        (number(typed), true)
    } else if typed < 0.0 || automatic == 0.0 {
        ("Off".to_string(), false)
    } else {
        let value: f32 = get("match_boost_value").parse().unwrap_or(45.0);
        (format!("Auto {}", number(value.min(automatic))), false)
    }
}

fn entries(list: &str) -> Vec<String> {
    list.split(',').map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect()
}

unsafe fn chosen_person() -> bool {
    let tag = format!("[{}]", (*core::ptr::addr_of!(PERSON)).0);
    entries(&get("match_boost_players")).iter().any(|e| e.ends_with(&tag))
}

unsafe fn general() {
    let (light, yellow) = (colour(0xae3154), colour(0xaebdec));
    let a = Area::new([120, 182, 770, 382], &[42, 9, 24, 9, 16], 8, 0);
    let value = |key: &str, pairs: &[(&str, &'static str)]| {
        let v = get(key);
        pairs.iter().find(|p| p.0 == v).map_or(pairs[0].1, |p| p.1)
    };
    let row = |r: usize, label: &str, text: &str| {
        a.text(0, r, light, label);
        a.button(2, r, false, yellow, text, ROW, r);
    };
    row(0, "Boost your own team", value("match_boost", &[("off", "No"), ("human", "Yes")]));
    row(1, "Automatic value", &get("match_boost_value"));
    a.button(1, 1, true, light, "-", ROW_LESS, 1);
    a.button(3, 1, true, light, "+", ROW_MORE, 1);
    row(2, "Typed values", value("match_boost_mode", &[("raise", "Only raise"), ("set", "Set exactly")]));
    row(3, "Attribute maximums", value("match_boost_limits", &[("on", "Applied"), ("off", "Off (up to 120)")]));
    row(4, "Squad", value("match_boost_squad", &[("all", "Both"), ("first", "First team"), ("reserves", "Reserves")]));
    row(5, "Grey players", value("match_boost_grey", &[("on", "Included"), ("off", "Left out")]));
    let person = &*core::ptr::addr_of!(PERSON);
    if person.0 != 0 {
        row(6, &person.1, if chosen_person() { "Boosted" } else { "Not boosted" });
    }
    a.text(0, 7, yellow, "Chosen (click to remove)");
    // the chosen players and clubs, two to a line
    let players = entries(&get("match_boost_players"));
    let clubs = entries(&get("match_boost_clubs"));
    let all: Vec<(u16, usize, &String)> = players.iter().enumerate().map(|(i, e)| (DROP_PLAYER, i, e))
        .chain(clubs.iter().enumerate().map(|(i, e)| (DROP_CLUB, i, e))).collect();
    let list = Area::new([120, 388, 770, 532], &[50, 50], 6, 0);
    if all.is_empty() {
        list.text(0, 0, light, "Nobody else chosen");
    }
    for (n, &(id, i, entry)) in all.iter().take(12).enumerate() {
        if n == 11 && all.len() > 12 {
            list.text(1, 5, light, &format!("and {} more", all.len() - 11));
        } else {
            list.button(n % 2, n / 2, false, light, entry, id, i);
        }
    }
}

unsafe fn attributes() {
    let (light, yellow) = (colour(0xae3154), colour(0xaebdec));
    let a = Area::new([116, 182, 774, 532], &[22, 7, 12, 7, 4, 22, 7, 12, 7], 17, 0);
    for (i, &(_, label, _)) in ATTRIBUTES.iter().enumerate() {
        let (column, row) = (if i < 17 { 0 } else { 5 }, i % 17);
        let (text, typed) = shown(i);
        a.text(column, row, light, label);
        a.button(column + 1, row, true, light, "-", LESS, i);
        a.button(column + 2, row, false, if typed { yellow } else { light }, &text, VALUE, i);
        a.button(column + 3, row, true, light, "+", MORE, i);
    }
}

unsafe extern "C" fn build() {
    let picture: unsafe extern "C" fn() = core::mem::transmute(0x41bfb0usize);
    let menu_bar: unsafe extern "C" fn(usize, usize) = core::mem::transmute(0x75db00usize);
    let heading: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x839590usize);
    let title: unsafe extern "thiscall" fn(usize, usize, usize, *const u8) = core::mem::transmute(0x803f30usize);
    let subtitle: unsafe extern "thiscall" fn(usize, *const u8, usize) = core::mem::transmute(0x803f80usize);
    picture();
    menu_bar(4, 0);
    title(0xb74450, heading(0), heading(1), b"Rust Tweaks\0".as_ptr());
    subtitle(0xb74450, b"Match Boost\0".as_ptr(), 0);
    let light = colour(0xae3184);
    let tabs = Area::new([120, 150, 770, 174], &[20, 20, 25, 20, 15], 1, 0);
    tabs.button(0, 0, true, if ATTRIBUTE_TAB { light } else { colour(0xaebdec) }, "General", TAB, 0);
    tabs.button(1, 0, true, if ATTRIBUTE_TAB { colour(0xaebdec) } else { light }, "Attributes", TAB, 1);
    if ATTRIBUTE_TAB {
        tabs.button(3, 0, true, light, &format!("Step: {}", { STEP_BY }), STEP, 0);
        tabs.button(4, 0, true, light, "All auto", CLEAR, 0);
    }
    // the dark panel behind the rows
    let panel: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55fba0usize);
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize;
    panel(display, 110, 178, 780, 540, 1, 0, 1, 0, 2, 0, usize::MAX);
    if ATTRIBUTE_TAB {
        attributes();
    } else {
        general();
    }
    let foot = Area::new([100, 555, 790, 590], &[75, 25], 1, 0);
    foot.button(0, 0, true, light, "Cancel", CANCEL, 0);
    foot.button(1, 0, true, light, "Ok", OK, 0);
}

// ---------- clicks ----------

/// - or + on an attribute: from "Auto" or "Off" it starts at the automatic value; going below 1 gives "Auto".
unsafe fn step_attribute(i: usize, direction: i32) {
    let Some(&(key, _, automatic)) = ATTRIBUTES.get(i) else { return };
    let key = format!("match_boost_{key}");
    let typed: f32 = get(&key).parse().unwrap_or(0.0);
    let from = if typed > 0.0 {
        typed
    } else if automatic == 0.0 {
        10.0
    } else {
        get("match_boost_value").parse::<f32>().unwrap_or(45.0).min(automatic).round()
    };
    let to = (from + (direction * STEP_BY) as f32).min(120.0);
    put(&key, if to < 1.0 { "0".to_string() } else { number(to) });
}

unsafe fn flip(key: &str, choices: &[&str]) {
    let v = get(key);
    let i = choices.iter().position(|c| *c == v).map_or(1, |i| (i + 1) % choices.len());
    put(key, choices[i].to_string());
}

unsafe fn general_row(row: usize) {
    match row {
        0 => flip("match_boost", &["off", "human"]),
        2 => flip("match_boost_mode", &["raise", "set"]),
        3 => flip("match_boost_limits", &["on", "off"]),
        4 => flip("match_boost_squad", &["all", "first", "reserves"]),
        5 => flip("match_boost_grey", &["on", "off"]),
        6 => {
            let person = &*core::ptr::addr_of!(PERSON);
            if person.0 != 0 {
                let tag = format!("[{}]", person.0);
                let mut list = entries(&get("match_boost_players"));
                if chosen_person() {
                    list.retain(|e| !e.ends_with(&tag));
                } else {
                    list.push(format!("{} {tag}", person.1).trim().to_string());
                }
                put("match_boost_players", list.join(", "));
            }
        }
        _ => {}
    }
}

unsafe fn remove(key: &str, i: usize) {
    let mut list = entries(&get(key));
    if i < list.len() {
        list.remove(i);
        put(key, list.join(", "));
    }
}

unsafe fn save() {
    let mut changed = 0;
    for (key, before, now) in draft().iter() {
        if before != now {
            if let Err(e) = botoes::set(key, now) {
                registro::linha(&format!("boost_screen: could not write tweaks.cfg ({e})"));
                return;
            }
            changed += 1;
        }
    }
    registro::linha(&format!("boost_screen: saved {changed} setting(s)"));
}

unsafe extern "C" fn input(index: i32) -> i32 {
    let i = index as i16;
    if i >= 0 {
        let widget = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize + 0xba966 + i as usize * 0x18c;
        let id = w(widget) as u16;
        if (FIRST_ID..=LAST_ID).contains(&id) {
            let data = d(widget + 0x40) as usize;
            match id {
                TAB => ATTRIBUTE_TAB = data == 1,
                STEP => STEP_BY = match STEP_BY { 1 => 5, 5 => 10, _ => 1 },
                LESS => step_attribute(data, -1),
                MORE => step_attribute(data, 1),
                VALUE => {
                    // a typed value goes back to automatic; automatic and "Off" swap
                    if let Some(&(key, _, _)) = ATTRIBUTES.get(data) {
                        let key = format!("match_boost_{key}");
                        let typed: f32 = get(&key).parse().unwrap_or(0.0);
                        put(&key, if typed == 0.0 { "-1".to_string() } else { "0".to_string() });
                    }
                }
                CLEAR => {
                    for a in ATTRIBUTES {
                        put(&format!("match_boost_{}", a.0), "0".to_string());
                    }
                }
                ROW => general_row(data),
                ROW_LESS | ROW_MORE => {
                    let v: i32 = get("match_boost_value").parse().unwrap_or(45);
                    let by = if id == ROW_LESS { -1 } else { 1 };
                    put("match_boost_value", (v + by).clamp(1, 120).to_string());
                }
                DROP_PLAYER => remove("match_boost_players", data),
                DROP_CLUB => remove("match_boost_clubs", data),
                OK => {
                    save();
                    return -9; // close
                }
                CANCEL => return -9,
                _ => {}
            }
            return -11; // draw again
        }
    }
    // the menu bar and the links, as the game's own screens do
    let menu: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(0x7615d0usize);
    let link: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(0x7643d0usize);
    let r = menu(index);
    if r != 0 {
        return r;
    }
    link(index)
}
