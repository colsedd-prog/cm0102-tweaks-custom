//! `boost_screen`: match boost, attribute freeze and weakening on a screen of the game, opened from the Action menu of
//! any profile ("Rust Tweaks screen"). Tabs Boost, Freeze and Weaken. General: the settings, the person the screen was
//! opened from and who is chosen. Attributes (Boost and Weaken): a - value + row for each of the 34 match attributes,
//! all of them or one group, with - and + for the whole group.
//! What is changed is a draft: Ok writes it to tweaks.cfg (the features read it again), Cancel drops it.

use super::*;

const PUSH_SCREEN: usize = 0x7fe600;

// widget ids
const TAB: u16 = 0x7d40; // data: BOOST, FREEZE, WEAKEN
const SUB: u16 = 0x7d41; // data: 0 General, 1 Attributes
const STEP: u16 = 0x7d42;
const LESS: u16 = 0x7d43; // data: the attribute
const VALUE: u16 = 0x7d44;
const MORE: u16 = 0x7d45;
const ROW: u16 = 0x7d46; // data: the General row
const ROW_LESS: u16 = 0x7d47;
const ROW_MORE: u16 = 0x7d48;
const DROP_PLAYER: u16 = 0x7d49; // data: its place in the list
const DROP_CLUB: u16 = 0x7d4a;
const OK: u16 = 0x7d4b;
const CANCEL: u16 = 0x7d4c;
const GROUP_PICK: u16 = 0x7d4d; // data: the group
const GROUP_LESS: u16 = 0x7d4e;
const GROUP_MORE: u16 = 0x7d4f;
const GROUP_RESET: u16 = 0x7d50;
const GROUP_OFF: u16 = 0x7d51;
const FIRST_ID: u16 = TAB;
const LAST_ID: u16 = GROUP_OFF;

const BOOST: usize = 0;
const FREEZE: usize = 1;
const WEAKEN: usize = 2;
const PREFIX: [&str; 3] = ["match_boost", "attribute_freeze", "weaken"];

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

const GROUPS: [(&str, &[&str]); 7] = [
    ("All", &[]),
    ("Physical", &["acceleration", "agility", "balance", "jumping", "pace", "stamina", "strength"]),
    ("Mental", &["aggression", "anticipation", "bravery", "creativity", "decisions", "flair", "off_the_ball", "positioning", "teamwork", "work_rate"]),
    ("Keeper", &["handling", "one_on_ones", "reflexes"]),
    ("Defence", &["heading", "marking", "tackling"]),
    ("Attack", &["crossing", "dribbling", "finishing", "long_shots", "passing", "set_pieces", "technique"]),
    ("Other", &["corners", "penalties", "throw_ins", "versatility"]),
];

/// A line of a General tab.
enum Row {
    /// (label, key, (value, shown) pairs): a click goes to the next one
    Choice(&'static str, &'static str, &'static [(&'static str, &'static str)]),
    /// (label, key, step, min, max): - and +
    Number(&'static str, &'static str, i32, i32, i32),
    /// the person the screen was opened from, in or out of the tab's people
    Person,
    /// his club, in or out of the tab's clubs
    Club,
}

const SQUADS: &[(&str, &str)] = &[("all", "Both"), ("first", "First team"), ("reserves", "Reserves")];
const NO_YES: &[(&str, &str)] = &[("off", "No"), ("on", "Yes")];
const COMPETITIONS: &[(&str, &str)] = &[("", "Every match"), ("intertoto", "Intertoto Cup"), ("champions", "Champions Cup"), ("uefa cup", "UEFA Cup"), ("fa cup", "FA Cup"), ("league cup", "League Cup"), ("friendly", "Friendlies")];

fn rows(tab: usize) -> &'static [Row] {
    match tab {
        BOOST => &[
            Row::Choice("Boost your own team", "match_boost", &[("off", "No"), ("human", "Yes")]),
            Row::Number("Automatic value", "match_boost_value", 1, 1, 120),
            Row::Choice("Typed values", "match_boost_mode", &[("raise", "Only raise"), ("set", "Set exactly")]),
            Row::Choice("Attribute maximums", "match_boost_limits", &[("on", "Applied"), ("off", "Off (up to 120)")]),
            Row::Choice("Squad", "match_boost_squad", SQUADS),
            Row::Choice("Grey players", "match_boost_grey", &[("on", "Included"), ("off", "Left out")]),
            Row::Choice("Only in", "match_boost_competitions", COMPETITIONS),
            Row::Person,
            Row::Club,
        ],
        FREEZE => &[
            Row::Choice("Freeze whole groups", "attribute_freeze", &[("off", "No"), ("human", "Human clubs"), ("all", "Everyone")]),
            Row::Choice("Squad", "attribute_freeze_squad", SQUADS),
            Row::Choice("Keep values above 20", "keep_attributes_over_20", NO_YES),
            Row::Number("Physio heal cap (0 = original)", "physio_heal_cap", 1, 0, 35),
            Row::Person,
            Row::Club,
        ],
        _ => &[
            Row::Choice("Weaken whoever plays you", "weaken_opponents", NO_YES),
            Row::Number("Condition % (0 = leave)", "weaken_condition", 5, 0, 100),
            Row::Number("Morale 1-20 (0 = leave)", "weaken_morale", 1, 0, 20),
            Row::Number("All attributes %", "weaken_attributes", 5, 10, 100),
            Row::Choice("Squad", "weaken_squad", SQUADS),
            Row::Choice("Grey players", "weaken_grey", &[("on", "Included"), ("off", "Left out")]),
            Row::Choice("Only in", "weaken_competitions", COMPETITIONS),
            Row::Person,
            Row::Club,
        ],
    }
}

/// The value a key has when tweaks.cfg does not say.
fn default_of(key: &str) -> &'static str {
    match key {
        "match_boost" | "attribute_freeze" | "keep_attributes_over_20" | "weaken_opponents" => "off",
        "match_boost_value" => "45",
        "match_boost_mode" => "raise",
        "match_boost_limits" | "match_boost_grey" | "weaken_grey" => "on",
        "match_boost_squad" | "attribute_freeze_squad" | "weaken_squad" => "all",
        "weaken_condition" => "65",
        "weaken_morale" => "1",
        "weaken_attributes" => "100",
        k if k.ends_with("_players") || k.ends_with("_clubs") || k.ends_with("_competitions") => "",
        _ => "0",
    }
}

struct Person {
    id: usize,
    name: String,
    player: bool,
    club: String, // "" if none, or a human manager's (which cannot be weakened)
    own_club: String,
}

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut ON: bool = false;
/// (key, what tweaks.cfg had, the draft)
static mut DRAFT: Vec<(String, String, String)> = Vec::new();
static mut SHOWN_TAB: usize = BOOST;
static mut ATTRIBUTE_TAB: bool = false;
static mut GROUP: usize = 0;
static mut STEP_BY: i32 = 1;
static mut PERSON: Option<Person> = None;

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
    if let Some(d) = draft().iter().find(|d| d.0 == key) {
        return d.2.clone();
    }
    let value = botoes::value(key).unwrap_or_else(|| default_of(key).to_string());
    draft().push((key.to_string(), value.clone(), value.clone()));
    value
}

unsafe fn put(key: &str, value: String) {
    get(key); // makes sure it is in the draft
    if let Some(d) = draft().iter_mut().find(|d| d.0 == key) {
        d.2 = value;
    }
}

/// Opens the screen on top of the profile.
pub(crate) unsafe fn open(person: usize) {
    *core::ptr::addr_of_mut!(PERSON) = (person >= 0x10000).then(|| {
        let club = d(person + 0x39);
        Person {
            id: d(person) as usize,
            name: botoes::name(person),
            player: d(person + 0x61) != 0,
            club: match botoes::other_club(person) {
                0 => String::new(),
                c => escolha::club_name(c),
            },
            own_club: if club < 0x10000 { String::new() } else { escolha::club_name(club) },
        }
    });
    draft().clear();
    (SHOWN_TAB, ATTRIBUTE_TAB, GROUP) = (BOOST, false, 0);
    let push: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize) = core::mem::transmute(PUSH_SCREEN);
    push(0xb74450, build as *const () as usize, input as *const () as usize, 1, 0, 0);
}

// ---------- drawing ----------

unsafe fn colour(at: usize) -> usize {
    w(at) as u16 as usize
}

struct Area(usize);

impl Area {
    unsafe fn new(rect: [usize; 4], columns: &[u8], rows: usize) -> Area {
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

fn entries(list: &str) -> Vec<String> {
    list.split(',').map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect()
}

/// The attributes of the shown group, by their place in the table.
unsafe fn members() -> Vec<usize> {
    let names = GROUPS[GROUP].1;
    (0..ATTRIBUTES.len()).filter(|&i| names.is_empty() || names.contains(&ATTRIBUTES[i].0)).collect()
}

unsafe fn attribute_key(i: usize) -> String {
    format!("{}_{}", PREFIX[SHOWN_TAB], ATTRIBUTES[i].0)
}

/// What an attribute's setting means: (text, is it a typed value).
unsafe fn shown(i: usize) -> (String, bool) {
    let typed: f32 = get(&attribute_key(i)).parse().unwrap_or(0.0);
    if SHOWN_TAB == WEAKEN {
        return if typed >= 1.0 { (format!("Max {}", number(typed)), true) } else { ("No limit".to_string(), false) };
    }
    let automatic = ATTRIBUTES[i].2;
    if typed > 0.0 {
        (number(typed), true)
    } else if typed < 0.0 || automatic == 0.0 {
        ("Off".to_string(), false)
    } else {
        let value: f32 = get("match_boost_value").parse().unwrap_or(45.0);
        (format!("Auto {}", number(value.min(automatic))), false)
    }
}

/// The list (players or clubs) of the shown tab.
unsafe fn list_key(clubs: bool) -> String {
    format!("{}_{}", PREFIX[SHOWN_TAB], if clubs { "clubs" } else { "players" })
}

unsafe fn general() {
    let (light, yellow) = (colour(0xae3154), colour(0xaebdec));
    let a = Area::new([120, 182, 770, 407], &[42, 9, 24, 9, 16], 10);
    let person = (*core::ptr::addr_of!(PERSON)).as_ref();
    for (r, row) in rows(SHOWN_TAB).iter().enumerate() {
        let line = |label: &str, text: &str| {
            a.text(0, r, light, label);
            a.button(2, r, false, yellow, text, ROW, r);
        };
        match row {
            Row::Choice(label, key, pairs) => {
                let v = get(key);
                let unknown = if key.ends_with("_competitions") && !v.is_empty() { v.as_str() } else { pairs[0].1 };
                line(label, pairs.iter().find(|p| p.0 == v).map_or(unknown, |p| p.1));
            }
            Row::Number(label, key, ..) => {
                line(label, &get(key));
                a.button(1, r, true, light, "-", ROW_LESS, r);
                a.button(3, r, true, light, "+", ROW_MORE, r);
            }
            Row::Person => {
                // boost and weaken act on players; freeze on anyone
                if let Some(p) = person.filter(|p| p.player || SHOWN_TAB == FREEZE) {
                    let tag = format!("[{}]", p.id);
                    let listed = entries(&get(&list_key(false))).iter().any(|e| e.ends_with(&tag));
                    line(&p.name, if listed { "Chosen" } else { "Not chosen" });
                }
            }
            Row::Club => {
                let club = person.map_or("", |p| if SHOWN_TAB == WEAKEN { &p.club } else { &p.own_club });
                if !club.is_empty() {
                    let listed = entries(&get(&list_key(true))).iter().any(|e| e.to_lowercase() == club);
                    line(club, if listed { "Chosen" } else { "Not chosen" });
                }
            }
        }
    }
    a.text(0, 9, yellow, "Chosen (click to remove)");
    let players = entries(&get(&list_key(false)));
    let clubs = entries(&get(&list_key(true)));
    let all: Vec<(u16, usize, &String)> = players.iter().enumerate().map(|(i, e)| (DROP_PLAYER, i, e))
        .chain(clubs.iter().enumerate().map(|(i, e)| (DROP_CLUB, i, e))).collect();
    let list = Area::new([120, 412, 770, 532], &[50, 50], 5);
    if all.is_empty() {
        list.text(0, 0, light, "Nobody chosen");
    }
    for (n, &(id, i, entry)) in all.iter().take(10).enumerate() {
        if n == 9 && all.len() > 10 {
            list.text(1, 4, light, &format!("and {} more", all.len() - 9));
        } else {
            list.button(n % 2, n / 2, false, light, entry, id, i);
        }
    }
}

unsafe fn attributes() {
    let (light, yellow) = (colour(0xae3154), colour(0xaebdec));
    let groups = Area::new([116, 180, 774, 202], &[1, 1, 1, 1, 1, 1, 1], 1);
    for (i, (name, _)) in GROUPS.iter().enumerate() {
        groups.button(i, 0, true, if i == GROUP { yellow } else { light }, name, GROUP_PICK, i);
    }
    let a = Area::new([116, 206, 774, 536], &[22, 7, 12, 7, 4, 22, 7, 12, 7], 17);
    for (n, i) in members().into_iter().enumerate() {
        let (column, row) = (if n < 17 { 0 } else { 5 }, n % 17);
        let (text, typed) = shown(i);
        a.text(column, row, light, ATTRIBUTES[i].1);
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
    let name: &[u8] = [&b"Match Boost\0"[..], b"Attribute Freeze\0", b"Weaken\0"][SHOWN_TAB];
    subtitle(0xb74450, name.as_ptr(), 0);
    let (light, yellow) = (colour(0xae3184), colour(0xaebdec));
    let tabs = Area::new([120, 150, 770, 174], &[14, 14, 14, 6, 17, 17, 18], 1);
    for (i, t) in ["Boost", "Freeze", "Weaken"].iter().enumerate() {
        tabs.button(i, 0, true, if i == SHOWN_TAB { yellow } else { light }, t, TAB, i);
    }
    if SHOWN_TAB != FREEZE {
        tabs.button(4, 0, true, if ATTRIBUTE_TAB { light } else { yellow }, "General", SUB, 0);
        tabs.button(5, 0, true, if ATTRIBUTE_TAB { yellow } else { light }, "Attributes", SUB, 1);
        if ATTRIBUTE_TAB {
            tabs.button(6, 0, true, light, &format!("Step: {}", { STEP_BY }), STEP, 0);
        }
    }
    // the dark panel behind the rows
    let panel: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55fba0usize);
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize) as usize;
    panel(display, 110, 178, 780, 540, 1, 0, 1, 0, 2, 0, usize::MAX);
    let grid = ATTRIBUTE_TAB && SHOWN_TAB != FREEZE;
    if grid {
        attributes();
    } else {
        general();
    }
    let foot = Area::new([100, 555, 790, 590], &[14, 14, 16, 16, 22, 18], 1);
    if grid {
        foot.button(0, 0, true, light, "Group -", GROUP_LESS, 0);
        foot.button(1, 0, true, light, "Group +", GROUP_MORE, 0);
        foot.button(2, 0, true, light, if SHOWN_TAB == WEAKEN { "No limits" } else { "Group auto" }, GROUP_RESET, 0);
        if SHOWN_TAB == BOOST {
            foot.button(3, 0, true, light, "Group off", GROUP_OFF, 0);
        }
    }
    foot.button(4, 0, true, light, "Cancel", CANCEL, 0);
    foot.button(5, 0, true, light, "Ok", OK, 0);
}

// ---------- clicks ----------

/// - or + on an attribute. Boost: from "Auto" or "Off" it starts at the automatic value, below 1 is "Auto".
/// Weaken: from "No limit" it starts at 10, below 1 is "No limit" again.
unsafe fn step_attribute(i: usize, direction: i32) {
    let Some(&(_, _, automatic)) = ATTRIBUTES.get(i) else { return };
    let key = attribute_key(i);
    let typed: f32 = get(&key).parse().unwrap_or(0.0);
    let from = if typed >= 1.0 {
        typed
    } else if SHOWN_TAB == WEAKEN || automatic == 0.0 {
        10.0
    } else {
        get("match_boost_value").parse::<f32>().unwrap_or(45.0).min(automatic).round()
    };
    let to = (from + (direction * STEP_BY) as f32).min(120.0);
    put(&key, if to < 1.0 { "0".to_string() } else { number(to) });
}

/// Adds the entry to the list, or takes out the ones `same` recognises.
unsafe fn flip_listed(key: &str, entry: String, same: &dyn Fn(&str) -> bool) {
    let mut list = entries(&get(key));
    if list.iter().any(|e| same(e)) {
        list.retain(|e| !same(e));
    } else {
        list.push(entry);
    }
    put(key, list.join(", "));
}

unsafe fn general_row(r: usize, direction: i32) {
    let person = (*core::ptr::addr_of!(PERSON)).as_ref();
    match rows(SHOWN_TAB).get(r) {
        Some(Row::Choice(_, key, pairs)) => {
            let v = get(key);
            let unknown = if key.ends_with("_competitions") && !v.is_empty() { 0 } else { 1 };
            let i = pairs.iter().position(|p| p.0 == v).map_or(unknown, |i| (i + 1) % pairs.len());
            put(key, pairs[i].0.to_string());
        }
        Some(&Row::Number(_, key, step, min, max)) if direction != 0 => {
            let v: i32 = get(key).parse().unwrap_or(min);
            put(key, (v + direction * step).clamp(min, max).to_string());
        }
        Some(Row::Person) => {
            if let Some(p) = person {
                let tag = format!("[{}]", p.id);
                flip_listed(&list_key(false), format!("{} {tag}", p.name).trim().to_string(), &|e| e.ends_with(&tag));
            }
        }
        Some(Row::Club) => {
            let club = person.map_or(String::new(), |p| if SHOWN_TAB == WEAKEN { p.club.clone() } else { p.own_club.clone() });
            if !club.is_empty() {
                flip_listed(&list_key(true), club.clone(), &|e| e.to_lowercase() == club);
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
                TAB => (SHOWN_TAB, ATTRIBUTE_TAB) = (data.min(WEAKEN), ATTRIBUTE_TAB && data != FREEZE),
                SUB => ATTRIBUTE_TAB = data == 1,
                STEP => STEP_BY = match STEP_BY { 1 => 5, 5 => 10, _ => 1 },
                LESS => step_attribute(data, -1),
                MORE => step_attribute(data, 1),
                VALUE => {
                    // a typed value goes back to automatic (or no limit); boost's automatic and "Off" swap
                    if data < ATTRIBUTES.len() {
                        let key = attribute_key(data);
                        let typed: f32 = get(&key).parse().unwrap_or(0.0);
                        put(&key, if typed == 0.0 && SHOWN_TAB == BOOST { "-1".to_string() } else { "0".to_string() });
                    }
                }
                GROUP_PICK => GROUP = data.min(GROUPS.len() - 1),
                GROUP_LESS | GROUP_MORE => {
                    for a in members() {
                        step_attribute(a, if id == GROUP_LESS { -1 } else { 1 });
                    }
                }
                GROUP_RESET | GROUP_OFF => {
                    for a in members() {
                        put(&attribute_key(a), if id == GROUP_OFF { "-1" } else { "0" }.to_string());
                    }
                }
                ROW => general_row(data, 0),
                ROW_LESS => general_row(data, -1),
                ROW_MORE => general_row(data, 1),
                DROP_PLAYER => remove(&list_key(false), data),
                DROP_CLUB => remove(&list_key(true), data),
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
