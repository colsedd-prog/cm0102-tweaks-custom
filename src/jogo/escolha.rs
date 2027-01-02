//! Shared by `match_boost` and `attribute_freeze`: reading tweaks.cfg again while the game runs, and choosing people.
//!
//! People named in a list are always chosen. Two people can have the same name, so an entry can say which one:
//! `john smith@arsenal` (club), `john smith:23` (age), both, or `[1234]` (the staff id, which tweaks.log reports for
//! every person a list matches; `john smith [1234]` asks for both). The groups (your team, listed clubs, everybody) can be narrowed by age, position,
//! side, squad and, for match boost, by leaving grey players out.

use super::*;
use std::time::{Instant, SystemTime};

const STAFF_COUNT: usize = 0xae2364;

/// Watches tweaks.cfg.
pub(crate) struct Watch {
    looked: Option<Instant>,
    stamp: Option<(SystemTime, u64)>,
}

impl Watch {
    pub(crate) const fn new() -> Watch {
        Watch { looked: None, stamp: None }
    }

    /// The file's `key = value` pairs, if it was saved since the last call. Looks at the disk at most once a second.
    pub(crate) fn changed(&mut self) -> Option<Vec<(String, String)>> {
        if self.looked.is_some_and(|t| t.elapsed().as_millis() < 1000) {
            return None;
        }
        self.looked = Some(Instant::now());
        let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
        let meta = std::fs::metadata(&path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        if self.stamp == Some(stamp) {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        self.stamp = Some(stamp);
        let text = String::from_utf8_lossy(&bytes);
        Some(
            text.lines()
                .filter_map(|l| l.split('#').next()?.split_once('='))
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .collect(),
        )
    }
}

/// The zero-terminated Latin-1 string at `at`, lower case.
unsafe fn text(at: usize, max: usize) -> String {
    if at < 0x10000 || at >= 0xffff_0000 {
        return String::new();
    }
    core::slice::from_raw_parts(at as *const u8, max).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>().trim().to_lowercase()
}

/// The club's long name, lower case ("" if none).
pub(crate) unsafe fn club_name(club: usize) -> String {
    if club < 0x10000 {
        String::new()
    } else {
        text(club + 4, 51)
    }
}

/// The club's short name, lower case.
pub(crate) unsafe fn club_short_name(club: usize) -> String {
    if club < 0x10000 {
        String::new()
    } else {
        text(club + 0x38, 26)
    }
}

pub(crate) fn names(v: &str) -> Vec<String> {
    v.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect()
}

/// One entry of a people list.
struct Who {
    name: String,
    club: Option<String>,
    age: Option<i32>,
    id: Option<usize>,
}

fn who(entry: &str) -> Who {
    // a trailing "[1234]" is the staff id; with a name, both must match
    let (entry, id) = match entry.strip_suffix(']').and_then(|e| e.rsplit_once('[')) {
        Some((rest, n)) if n.trim().parse::<usize>().is_ok() => (rest.trim(), n.trim().parse().ok()),
        _ => (entry, None),
    };
    let (rest, age) = match entry.rsplit_once(':') {
        Some((rest, age)) if age.trim().parse::<i32>().is_ok() => (rest, age.trim().parse().ok()),
        _ => (entry, None),
    };
    let (name, club) = match rest.split_once('@') {
        Some((name, club)) => (name.trim(), Some(club.trim().to_string())),
        None => (rest.trim(), None),
    };
    Who { name: name.to_string(), club, age, id }
}

/// "21", "18-23", "30+" or "-21".
fn ages(v: &str) -> Option<(i32, i32)> {
    let v = v.trim();
    if let Some(low) = v.strip_suffix('+') {
        return Some((low.trim().parse().ok()?, 200));
    }
    match v.split_once('-') {
        Some((low, high)) => Some((if low.trim().is_empty() { 0 } else { low.trim().parse().ok()? }, high.trim().parse().ok()?)),
        None => v.parse().ok().map(|n| (n, n)),
    }
}

/// Bits over the player sheet's positions, +0xf to +0x16.
fn positions(v: &str) -> u8 {
    names(v).iter().fold(0, |bits, n| {
        bits | match n.as_str() {
            "gk" => 1,
            "sw" => 2,
            "d" => 4,
            "dm" => 8,
            "m" => 16,
            "am" => 32,
            "st" | "att" | "f" | "s" => 64,
            "wb" => 128,
            _ => 0,
        }
    })
}

/// Bits over the sides, +0x17 to +0x19.
fn sides(v: &str) -> u8 {
    names(v).iter().fold(0, |bits, n| {
        bits | match n.as_str() {
            "right" | "r" => 1,
            "left" | "l" => 2,
            "centre" | "center" | "central" | "c" => 4,
            _ => 0,
        }
    })
}

pub(crate) struct Group {
    pub(crate) human: bool,
    pub(crate) all: bool,
    clubs: Vec<String>,
    players: Vec<Who>,
    age: Option<(i32, i32)>,
    positions: u8,
    sides: u8,
    squad: u8, // 0 both, 1 first team, 2 reserves
    grey: bool,
    competitions: Vec<String>, // boost and weaken: only in matches of these ("" = every match)
    reported: Vec<usize>,
}

impl Group {
    pub(crate) const fn new() -> Group {
        Group { human: false, all: false, clubs: Vec::new(), players: Vec::new(), age: None, positions: 0, sides: 0, squad: 0, grey: true, competitions: Vec::new(), reported: Vec::new() }
    }

    /// Takes one of this group's list and filter keys; anything else is ignored.
    pub(crate) fn key(&mut self, key: &str, v: &str) {
        match key {
            "match_boost_players" | "attribute_freeze_players" | "weaken_players" => self.players = names(v).iter().map(|e| who(e)).collect(),
            "match_boost_clubs" | "attribute_freeze_clubs" | "weaken_clubs" => self.clubs = names(v),
            "match_boost_age" | "attribute_freeze_age" | "weaken_age" => self.age = ages(v),
            "match_boost_positions" | "attribute_freeze_positions" | "weaken_positions" => self.positions = positions(v),
            "match_boost_sides" | "attribute_freeze_sides" | "weaken_sides" => self.sides = sides(v),
            "match_boost_squad" | "attribute_freeze_squad" | "weaken_squad" => self.squad = match v { "first" => 1, "reserves" => 2, _ => 0 },
            "match_boost_grey" | "weaken_grey" => self.grey = v != "off",
            "match_boost_competitions" | "weaken_competitions" => self.competitions = names(v),
            _ => {}
        }
    }

    pub(crate) fn any(&self) -> bool {
        self.human || self.all || !self.clubs.is_empty() || !self.players.is_empty()
    }

    pub(crate) fn summary(&self) -> String {
        format!("all {}, human {}, {} name(s), {} club(s)", if self.all { "yes" } else { "no" }, if self.human { "yes" } else { "no" }, self.players.len(), self.clubs.len())
    }

    /// Is this person (a staff record, 0 if unknown) at this club (0 if none) chosen?
    pub(crate) unsafe fn has(&mut self, person: usize, club: usize, label: &str) -> bool {
        let club_names = if club >= 0x10000 && (!self.clubs.is_empty() || !self.players.is_empty()) {
            (text(club + 4, 51), text(club + 0x38, 26))
        } else {
            (String::new(), String::new())
        };
        if !self.players.is_empty() && person >= 0x10000 && self.named(person, &club_names, label) {
            return true;
        }
        let mut grouped = self.all;
        if !grouped && club >= 0x10000 {
            // the managers are the last 16 staff: a club managed by one of them is a human's
            let manager = d(club + 0xcf);
            grouped = (self.human && manager >= 0x10000 && d(manager) + 16 >= d(STAFF_COUNT))
                || self.clubs.iter().any(|c| *c == club_names.0 || *c == club_names.1);
        }
        grouped && self.passes(person)
    }

    unsafe fn named(&mut self, person: usize, club: &(String, String), label: &str) -> bool {
        let id = d(person);
        let age = *((person + 0x18) as *const i8) as i32;
        let (first, second, common) = (text(d(person + 4), 50), text(d(person + 8), 50), text(d(person + 0xc), 50));
        let full = format!("{first} {second}");
        // the in-game button writes names without the characters that mean something in a list
        let plain = |s: &str| s.chars().filter(|&c| !matches!(c, ',' | '#' | '[' | ']' | '@' | ':')).collect::<String>();
        let found = self.players.iter().any(|w| {
            if w.id.is_some_and(|wanted| wanted != id) {
                return false;
            }
            let name_matches = w.name == full || (!second.is_empty() && w.name == second) || (!common.is_empty() && w.name == common);
            let by_id = w.id.is_some()
                && (w.name.is_empty() || name_matches || w.name == plain(&full).trim() || w.name == plain(&common).trim() || w.name == plain(&first).trim());
            (by_id || name_matches) && w.age.map_or(true, |a| a == age) && w.club.as_ref().map_or(true, |c| *c == club.0 || *c == club.1)
        });
        if found && !self.reported.contains(&id) && self.reported.len() < 200 {
            self.reported.push(id);
            registro::linha(&format!("{label}: matched {full} {common} [{id}] (age {age}, {})", if club.0.is_empty() { "no club" } else { &club.0 }));
        }
        found
    }

    /// Is the match this match player is in one of `competitions`? Part of a name is enough ("intertoto").
    pub(crate) unsafe fn in_competition(&self, player: usize) -> bool {
        if self.competitions.is_empty() {
            return true;
        }
        // match player +0x19e: the engine; engine +0x4792: its fixture; fixture +0: the competition id
        let engine = d(player + 0x19e);
        let fixture = if engine < 0x10000 { 0 } else { d(engine + 0x4792) };
        if fixture < 0x10000 {
            return false;
        }
        let (id, table) = (d(fixture) as i32, d(0xae23d0));
        let name = if id < 0 || table < 0x10000 { String::new() } else { text(table + 107 * id as usize + 4, 50) };
        let friendly = matches!(*((fixture + 0x3a) as *const u8), 1 | 9);
        self.competitions.iter().any(|c| (c == "friendly" && friendly) || name.contains(c.as_str()))
    }

    pub(crate) unsafe fn passes(&self, person: usize) -> bool {
        let filtered = self.age.is_some() || self.positions != 0 || self.sides != 0 || self.squad != 0;
        if person < 0x10000 {
            return !filtered;
        }
        // grey players are virtual people numbered after the database's staff
        if !self.grey && d(person) >= d(STAFF_COUNT) {
            return false;
        }
        if let Some((low, high)) = self.age {
            let age = *((person + 0x18) as *const i8) as i32;
            if age < low || age > high {
                return false;
            }
        }
        if self.positions != 0 || self.sides != 0 {
            let sheet = d(person + 0x61);
            if sheet < 0x10000 {
                return false;
            }
            // 15 of 20 and above counts as able to play there
            let able = |from: usize, bits: u8| (0..8).any(|i| bits & (1 << i) != 0 && *((sheet + from + i) as *const i8) >= 15);
            if (self.positions != 0 && !able(0xf, self.positions)) || (self.sides != 0 && !able(0x17, self.sides)) {
                return false;
            }
        }
        let reserves = *((person + 0x5e) as *const u8) & 2 != 0;
        !(self.squad == 1 && reserves || self.squad == 2 && !reserves)
    }
}
